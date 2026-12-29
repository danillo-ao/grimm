use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use chrono::{DateTime, Local};
use clap::{Args, Parser, Subcommand};
use grimm_core::contexts::merge::application::Merges;
use grimm_core::contexts::merge::domain::{
    Choice, Chunk, MergeDocument, MergeSession, OperationKind, Side, SideState, Whitespace, lines,
};
use grimm_core::contexts::merge::infrastructure::GitMergeRepository;
use grimm_core::contexts::repository::application::RepositoryReader;
use grimm_core::contexts::repository::domain::{ChangeKind, Head};
use grimm_core::contexts::repository::infrastructure::GitRepository;
use grimm_core::contexts::workspace::domain::Workspace;
use grimm_core::contexts::workspace::infrastructure::user_workspaces;
use grimm_core::{Error, Result};

/// Git Review, Integration & Merge Manager
#[derive(Parser)]
#[command(name = "grimm", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Abre um projeto e o torna ativo
    Open {
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Lista os projetos abertos
    Projects,
    /// Seleciona o projeto em que o Grimm atua
    Use { project: String },
    /// Fecha um projeto, sem apagar nada do disco
    Close { project: String },
    /// Mostra o HEAD e os arquivos alterados
    Status,
    /// Lista as branches locais e remotas
    Branches,
    /// Lista os commits mais recentes
    Commits {
        #[arg(short = 'n', long, default_value_t = 50)]
        limit: u32,
    },
    /// Lista as tags
    Tags,
    /// Lista os remotes
    Remotes,
    /// Lista os stashes
    Stashes,
    /// Lista os arquivos em conflito
    Conflicts,
    /// Resolve um arquivo; sem opções, pergunta trecho a trecho
    Resolve {
        /// Caminho a partir da raiz do projeto
        file: String,
        #[command(flatten)]
        with: ResolveWith,
    },
    /// Conclui o merge, rebase, cherry-pick ou revert em andamento
    Continue,
}

#[derive(Args)]
#[group(multiple = false)]
struct ResolveWith {
    /// Fica com a nossa versão inteira
    #[arg(long)]
    ours: bool,
    /// Fica com a versão deles inteira
    #[arg(long)]
    theirs: bool,
    /// Aceita o arquivo como está no disco
    #[arg(long)]
    as_is: bool,
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        // A closed pipe, as in `grimm commits | head`, is not a failure.
        Err(Error::Io(e)) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("grimm: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<()> {
    let workspaces = user_workspaces()?;
    let repository = || Ok::<_, Error>(GitRepository { root: workspaces.active()?.root });
    let merges =
        || Ok::<_, Error>(Merges { repository: GitMergeRepository { root: workspaces.active()?.root } });
    match command {
        Command::Open { path } => print_projects(&workspaces.open(&path)?),
        Command::Projects => print_projects(&workspaces.list()?),
        Command::Use { project } => print_projects(&workspaces.activate(&project)?),
        Command::Close { project } => print_projects(&workspaces.close(&project)?),
        Command::Status => print_status(&repository()?),
        Command::Branches => table(
            repository()?.branches()?.into_iter().map(|b| {
                let upstream = b.upstream.map_or(String::new(), |u| match u.gone {
                    true => format!("{} (removida)", u.name),
                    false => format!("{} +{} -{}", u.name, u.ahead, u.behind),
                });
                let mark = if b.is_current { "* " } else { "  " };
                [format!("{mark}{}", b.name), upstream, b.hash, b.subject]
            }),
            "Nenhuma branch.",
        ),
        Command::Commits { limit } => table(
            repository()?.commits(limit)?.into_iter().map(|c| {
                let refs =
                    if c.refs.is_empty() { String::new() } else { format!(" ({})", c.refs.join(", ")) };
                [c.hash, date(c.date), c.author, c.subject + &refs]
            }),
            "Nenhum commit.",
        ),
        Command::Tags => table(
            repository()?.tags()?.into_iter().map(|t| [t.name, t.commit, date(t.date), t.subject]),
            "Nenhuma tag.",
        ),
        Command::Remotes => {
            table(repository()?.remotes()?.into_iter().map(|r| [r.name, r.url]), "Nenhum remote.")
        }
        Command::Stashes => table(
            repository()?.stashes()?.into_iter().map(|s| [s.name, date(s.date), s.message]),
            "Nenhum stash.",
        ),
        Command::Conflicts => print_session(&merges()?.session()?),
        Command::Resolve { file, with } => {
            let merges = merges()?;
            match with {
                ResolveWith { ours: true, .. } => merges.take(&file, Side::Ours)?,
                ResolveWith { theirs: true, .. } => merges.take(&file, Side::Theirs)?,
                ResolveWith { as_is: true, .. } => merges.accept_disk(&file)?,
                _ => resolve_interactively(&merges, &file)?,
            }
            print_session(&merges.session()?)
        }
        Command::Continue => {
            let session = merges()?.finish()?;
            match session.operation {
                None => writeln!(io::stdout(), "Concluído.")?,
                Some(_) => print_session(&session)?,
            }
            Ok(())
        }
    }
}

fn resolve_interactively(merges: &Merges<GitMergeRepository>, file: &str) -> Result<()> {
    let open = merges.open(file, Whitespace::Keep)?;
    let session = merges.session()?;
    let total = open.document.conflicts().count();
    let mut current = 0;
    let content = open.document.compose(|chunk| {
        current += 1;
        ask(&open.document, chunk, &session, current, total)
    })?;
    merges.save(file, &content, &open.revision)
}

fn ask(
    document: &MergeDocument,
    chunk: &Chunk,
    session: &MergeSession,
    n: usize,
    total: usize,
) -> Result<Choice> {
    let mut out = io::stdout().lock();
    writeln!(out, "\nConflito {n} de {total}")?;
    for (key, label, text, range) in [
        ("n", &session.ours_label, &document.ours, &chunk.ours),
        ("d", &session.theirs_label, &document.theirs, &chunk.theirs),
    ] {
        writeln!(out, "[{key}] {label}")?;
        for line in &lines(text)[range.clone()] {
            writeln!(out, "    {line}")?;
        }
    }
    loop {
        write!(out, "Ficar com [n]osso, [d]eles ou [a]mbos? ")?;
        out.flush()?;
        let mut answer = String::new();
        if io::stdin().lock().read_line(&mut answer)? == 0 {
            // Nothing has been written yet, so leaving here keeps the conflict untouched.
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "resolução cancelada; nada foi gravado",
            )
            .into());
        }
        match answer.trim().to_lowercase().as_str() {
            "n" => return Ok(Choice::Ours),
            "d" => return Ok(Choice::Theirs),
            "a" => return Ok(Choice::Both),
            _ => {}
        }
    }
}

fn print_projects(workspace: &Workspace) -> Result<()> {
    let active = workspace.active().map(|p| p.root.clone());
    table(
        workspace.projects().iter().map(|p| {
            let mark = if active.as_ref() == Some(&p.root) { "* " } else { "  " };
            let missing = if p.root.exists() { "" } else { " (pasta não encontrada)" };
            [format!("{mark}{}", p.name), format!("{}{missing}", p.root.display())]
        }),
        "Nenhum projeto aberto. Use: grimm open <pasta>",
    )
}

fn print_status(repository: &GitRepository) -> Result<()> {
    let status = repository.status()?;
    let mut out = io::stdout().lock();
    match status.head {
        Head::Branch(name) => writeln!(out, "Na branch {name}")?,
        Head::Detached(hash) => writeln!(out, "HEAD solto em {hash}")?,
        Head::Unborn(name) => writeln!(out, "Na branch {name}, ainda sem commits")?,
    }
    drop(out);
    let name = |kind: Option<ChangeKind>| kind.map_or("", change_name).to_owned();
    table(
        status.changes.into_iter().map(|c| {
            let path = match c.original_path {
                Some(from) => format!("{from} -> {}", c.path),
                None => c.path,
            };
            [name(c.staged), name(c.unstaged), path]
        }),
        "Nada alterado.",
    )
}

fn change_name(kind: ChangeKind) -> &'static str {
    match kind {
        ChangeKind::Added => "adicionado",
        ChangeKind::Modified => "modificado",
        ChangeKind::Deleted => "excluído",
        ChangeKind::Renamed => "renomeado",
        ChangeKind::Copied => "copiado",
        ChangeKind::TypeChanged => "tipo alterado",
        ChangeKind::Untracked => "não rastreado",
        ChangeKind::Conflicted => "em conflito",
    }
}

fn print_session(session: &MergeSession) -> Result<()> {
    if let Some(kind) = session.operation {
        let name = match kind {
            OperationKind::Merge => "Merge",
            OperationKind::Rebase => "Rebase",
            OperationKind::CherryPick => "Cherry-pick",
            OperationKind::Revert => "Revert",
        };
        writeln!(
            io::stdout(),
            "{name} em andamento: {} (nosso) e {} (deles)",
            session.ours_label,
            session.theirs_label
        )?;
    }
    let state = |state: SideState| match state {
        SideState::Modified => "modificado",
        SideState::Added => "adicionado",
        SideState::Deleted => "excluído",
        SideState::Absent => "ausente",
    };
    let empty = match session.operation {
        Some(_) => "Nenhum conflito. Conclua com: grimm continue",
        None => "Nenhum conflito.",
    };
    table(
        session.files.iter().map(|f| {
            [format!("nosso: {}", state(f.ours)), format!("deles: {}", state(f.theirs)), f.path.clone()]
        }),
        empty,
    )
}

fn date(unix: i64) -> String {
    DateTime::from_timestamp(unix, 0)
        .map(|d| d.with_timezone(&Local).format("%d/%m/%Y %H:%M").to_string())
        .unwrap_or_default()
}

/// Pads every column but the last.
fn table<const N: usize>(rows: impl Iterator<Item = [String; N]>, empty: &str) -> Result<()> {
    let rows: Vec<_> = rows.collect();
    let mut out = io::stdout().lock();
    if rows.is_empty() {
        writeln!(out, "{empty}")?;
    }
    let widths: [usize; N] =
        std::array::from_fn(|i| rows.iter().map(|r| r[i].chars().count()).max().unwrap_or(0));
    for row in &rows {
        let mut line = String::new();
        for (cell, width) in row.iter().zip(widths) {
            line += &format!("{cell:<width$}  ");
        }
        writeln!(out, "{}", line.trim_end())?;
    }
    Ok(())
}
