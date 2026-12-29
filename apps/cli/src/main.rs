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
use grimm_core::contexts::repository::application::{
    RepositoryReader, act_on_stash, fetch, insights, save_stash, tree,
};
use grimm_core::contexts::repository::domain::{
    ChangeKind, Commit, Diff, Distance, GraphRow, Head, Insights, StashAction, Upstream,
};
use grimm_core::contexts::repository::infrastructure::GitRepository;
use grimm_core::contexts::settings::application::SettingsStore;
use grimm_core::contexts::settings::domain::{CliSettings, Whitespace as Spacing};
use grimm_core::contexts::settings::infrastructure::user_settings;
use grimm_core::contexts::updates::application::{current, newer};
use grimm_core::contexts::updates::infrastructure::user_releases;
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
        /// Quantos listar; sem isto, vale o de `grimm config`
        #[arg(short = 'n', long)]
        limit: Option<u32>,
    },
    /// Desenha a árvore de commits de todas as branches
    Tree {
        #[arg(short = 'n', long, default_value_t = 50)]
        limit: u32,
    },
    /// Mostra a mensagem e os arquivos de um commit
    Show { commit: String },
    /// Compara uma branch com outra
    Compare {
        branch: String,
        /// Sem ela, a branch padrão
        base: Option<String>,
    },
    /// Analisa o histórico: contribuidores, linhas, horários e arquivos
    Insights,
    /// Lista as tags
    Tags,
    /// Lista os remotes
    Remotes,
    /// Busca dos remotes o que há de novo, sem mexer nas suas branches nem nos arquivos
    Fetch,
    /// Lista os stashes
    Stashes,
    /// Guarda, aplica ou exclui um stash
    #[command(subcommand)]
    Stash(StashCommand),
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
    /// Mostra as configurações da linha de comando, depois de mudar as que forem dadas
    Config {
        /// Quantos commits `grimm commits` lista
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        commits: Option<u32>,
        /// Os espaços que `grimm resolve` compara: todos, menos os das pontas ou nenhum
        #[arg(long, value_parser = SPACINGS.map(|(name, ..)| name))]
        whitespace: Option<String>,
    },
    /// Diz se há uma versão nova do Grimm
    Update,
}

/// The name of each way to compare spacing, how it is saved and what the merge does with it.
const SPACINGS: [(&str, Spacing, Whitespace); 3] = [
    ("keep", Spacing::Keep, Whitespace::Keep),
    ("trim", Spacing::Trim, Whitespace::Trim),
    ("ignore", Spacing::Ignore, Whitespace::Ignore),
];

fn spacing(cli: &CliSettings) -> (&'static str, Whitespace) {
    let (name, _, whitespace) =
        SPACINGS.into_iter().find(|(_, s, _)| *s == cli.whitespace).expect("every spacing is listed");
    (name, whitespace)
}

#[derive(Subcommand)]
enum StashCommand {
    /// Guarda todas as alterações, inclusive arquivos não rastreados
    Save {
        #[arg(short, long, default_value = "")]
        message: String,
    },
    /// Traz as alterações de volta e mantém o stash
    Apply {
        /// Número do stash ou stash@{n}
        #[arg(default_value = "0")]
        stash: String,
    },
    /// Traz as alterações de volta e remove o stash
    Pop {
        /// Número do stash ou stash@{n}
        #[arg(default_value = "0")]
        stash: String,
    },
    /// Aplica o stash em uma branch nova, criada onde ele nasceu
    Branch {
        name: String,
        /// Número do stash ou stash@{n}
        #[arg(default_value = "0")]
        stash: String,
    },
    /// Exclui o stash; as alterações guardadas nele se perdem
    Drop {
        /// Número do stash ou stash@{n}
        stash: String,
    },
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
        Command::Branches => print_branches(&repository()?),
        Command::Commits { limit } => table(
            repository()?.commits(limit.unwrap_or(cli_settings()?.commit_limit))?.into_iter().map(|c| {
                let refs = refs(&c);
                [c.hash, date(c.date), c.author, c.subject + &refs]
            }),
            "Nenhum commit.",
        ),
        Command::Tree { limit } => print_tree(&tree(&repository()?, limit)?),
        Command::Show { commit } => print_commit(&repository()?, &commit),
        Command::Compare { branch, base } => print_comparison(&repository()?, &branch, base),
        Command::Insights => print_insights(&insights(&repository()?, Local::now().timestamp() + 1)?),
        Command::Tags => table(
            repository()?.tags()?.into_iter().map(|t| [t.name, t.commit, date(t.date), t.subject]),
            "Nenhuma tag.",
        ),
        Command::Remotes => {
            table(repository()?.remotes()?.into_iter().map(|r| [r.name, r.url]), "Nenhum remote.")
        }
        Command::Fetch => {
            let repository = repository()?;
            fetch(&repository)?;
            print_status(&repository)
        }
        Command::Stashes => print_stashes(&repository()?),
        Command::Stash(command) => {
            let repository = repository()?;
            let (stash, action) = match command {
                StashCommand::Save { message } => {
                    save_stash(&repository, &message)?;
                    return print_stashes(&repository);
                }
                StashCommand::Apply { stash } => (stash, StashAction::Apply),
                StashCommand::Pop { stash } => (stash, StashAction::Pop),
                StashCommand::Branch { name, stash } => (stash, StashAction::Branch(name)),
                StashCommand::Drop { stash } => (stash, StashAction::Drop),
            };
            let named = |name: &str| name == stash || name == format!("stash@{{{stash}}}");
            let chosen = repository.stashes()?.into_iter().find(|s| named(&s.name));
            act_on_stash(&repository, &chosen.ok_or(Error::StashNotFound)?.hash, &action)?;
            print_stashes(&repository)
        }
        Command::Conflicts => print_session(&merges()?.session()?),
        Command::Resolve { file, with } => {
            let merges = merges()?;
            match with {
                ResolveWith { ours: true, .. } => merges.take(&file, Side::Ours)?,
                ResolveWith { theirs: true, .. } => merges.take(&file, Side::Theirs)?,
                ResolveWith { as_is: true, .. } => merges.accept_disk(&file)?,
                _ => resolve_interactively(&merges, &file, spacing(&cli_settings()?).1)?,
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
        Command::Config { commits, whitespace } => {
            let store = user_settings()?;
            let mut settings = store.load()?;
            let before = settings.clone();
            settings.cli.commit_limit = commits.unwrap_or(settings.cli.commit_limit);
            if let Some(chosen) = SPACINGS.iter().find(|(name, ..)| whitespace.as_deref() == Some(name)) {
                settings.cli.whitespace = chosen.1;
            }
            if settings != before {
                store.save(&settings)?;
            }
            let rows = [
                ["commits".into(), settings.cli.commit_limit.to_string()],
                ["whitespace".into(), spacing(&settings.cli).0.into()],
            ];
            table(rows.into_iter(), "")
        }
        Command::Update => {
            let releases = user_releases()?;
            let mut out = io::stdout();
            match newer(&releases)? {
                Some(version) => {
                    writeln!(out, "Versão {version} disponível (esta é a {}).", current())?;
                    writeln!(out, "Baixe em {}", releases.page(version))?;
                }
                None => writeln!(out, "O Grimm {} é a versão mais recente.", current())?,
            }
            Ok(())
        }
    }
}

fn cli_settings() -> Result<CliSettings> {
    Ok(user_settings()?.load()?.cli)
}

fn resolve_interactively(
    merges: &Merges<GitMergeRepository>,
    file: &str,
    whitespace: Whitespace,
) -> Result<()> {
    let open = merges.open(file, whitespace)?;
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
    let branches = repository.branches()?;
    let upstream = branches.iter().find(|b| b.is_current).and_then(|b| b.upstream.as_ref());
    if let Some(upstream) = upstream {
        let fetched = repository.last_fetch()?.map(|at| format!(" (última busca em {})", date(at)));
        writeln!(out, "{}{}", upstream_text(upstream), fetched.unwrap_or_default())?;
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

fn distance_text(Distance { ahead, behind }: Distance) -> String {
    match (ahead, behind) {
        (0, 0) => "em dia".into(),
        (_, 0) => format!("{ahead} à frente"),
        (0, _) => format!("{behind} atrás"),
        _ => format!("{ahead} à frente, {behind} atrás"),
    }
}

fn upstream_text(upstream: &Upstream) -> String {
    let Upstream { name, ahead, behind, gone } = upstream;
    match gone {
        true => format!("{name}: removida do remote"),
        false => format!("{name}: {}", distance_text(Distance { ahead: *ahead, behind: *behind })),
    }
}

fn print_branches(repository: &GitRepository) -> Result<()> {
    let default = repository.default_branch()?.unwrap_or_default();
    table(
        repository.branches()?.into_iter().map(|b| {
            let upstream = match &b.upstream {
                Some(upstream) => upstream_text(upstream),
                None if b.is_remote => String::new(),
                None => "sem upstream".into(),
            };
            let base = match b.base {
                Some(_) if b.name == default => "padrão".into(),
                Some(Distance { ahead: 0, behind: 0 }) => "integrada".into(),
                Some(Distance { ahead: 0, behind }) => format!("integrada, {behind} atrás"),
                base => base.map_or(String::new(), distance_text),
            };
            let mark = if b.is_current { "* " } else { "  " };
            [format!("{mark}{}", b.name), upstream, base, b.hash, b.subject]
        }),
        "Nenhuma branch.",
    )
}

fn refs(commit: &Commit) -> String {
    if commit.refs.is_empty() { String::new() } else { format!(" ({})", commit.refs.join(", ")) }
}

/// The lanes of a row, two columns each.
fn lanes(row: &GraphRow) -> String {
    let ends = || row.above.iter().chain(&row.below).copied().chain([row.lane]);
    let (first, last) = (ends().min().unwrap_or(row.lane), ends().max().unwrap_or(row.lane));
    let mut drawing = String::new();
    for lane in 0..row.width() {
        let up = row.above.contains(&lane) || row.through.contains(&lane);
        let down = row.below.contains(&lane) || row.through.contains(&lane);
        let (left, right) = (first < lane && lane <= last, first <= lane && lane < last);
        drawing.push(match (up, down, left, right) {
            _ if lane == row.lane => '●',
            (true, true, false, false) => '│',
            (true, true, true, true) => '┼',
            (true, true, true, false) => '┤',
            (true, true, false, true) => '├',
            (true, false, true, true) => '┴',
            (true, false, true, false) => '┘',
            (true, false, false, _) => '└',
            (false, true, true, true) => '┬',
            (false, true, true, false) => '┐',
            (false, true, false, _) => '┌',
            (false, false, true, true) => '─',
            (false, false, ..) => ' ',
        });
        drawing.push(if right { '─' } else { ' ' });
    }
    drawing
}

fn print_tree(rows: &[GraphRow]) -> Result<()> {
    table(
        rows.iter().map(|row| {
            let c = &row.commit;
            [
                lanes(row).trim_end().to_owned(),
                c.hash.clone(),
                date(c.date),
                c.author.clone(),
                c.subject.clone() + &refs(c),
            ]
        }),
        "Nenhum commit.",
    )
}

fn print_files(diff: Diff) -> Result<()> {
    writeln!(io::stdout())?;
    table(
        diff.files.into_iter().map(|(kind, file)| {
            let (added, removed) = match file.lines {
                Some((added, removed)) => (format!("+{added}"), format!("-{removed}")),
                None => ("binário".into(), String::new()),
            };
            let path = match file.original_path {
                Some(from) => format!("{from} -> {}", file.path),
                None => file.path,
            };
            [change_name(kind).into(), added, removed, path]
        }),
        "Nenhum arquivo mudou.",
    )
}

fn print_commit(repository: &GitRepository, revision: &str) -> Result<()> {
    let details = repository.commit(revision)?;
    let commit = &details.commit;
    let mut out = io::stdout().lock();
    writeln!(out, "Commit {}{}", commit.hash, refs(commit))?;
    if !commit.parents.is_empty() {
        writeln!(out, "Pais   {}", commit.parents.join(", "))?;
    }
    writeln!(out, "Autor  {} <{}>\nData   {}", commit.author, details.email, date(commit.date))?;
    writeln!(out, "\n{}", commit.subject)?;
    if !details.body.is_empty() {
        writeln!(out, "\n{}", details.body)?;
    }
    drop(out);
    print_files(details.diff)
}

fn print_comparison(repository: &GitRepository, branch: &str, base: Option<String>) -> Result<()> {
    const LIMIT: u32 = 200;
    let base = match base {
        Some(base) => base,
        None => repository.default_branch()?.ok_or(Error::NoDefaultBranch)?,
    };
    let found = repository.compare(&base, branch, LIMIT)?;
    for (name, commits) in [(branch, found.ahead), (base.as_str(), found.behind)] {
        let more = if commits.len() == LIMIT as usize { "+" } else { "" };
        writeln!(io::stdout(), "Só em {name}: {}{more}", commits.len())?;
        for c in commits {
            writeln!(io::stdout(), "  {}  {}  {}", c.hash, date(c.date), c.subject)?;
        }
    }
    print_files(found.diff)
}

fn print_insights(insights: &Insights) -> Result<()> {
    let title = |name: &str| writeln!(io::stdout(), "\n{name}");
    writeln!(io::stdout(), "{} commits e {} arquivos no HEAD", insights.commits, insights.tracked)?;
    title("Linhas por período de 30 dias")?;
    let day = |unix| date(unix).chars().take(10).collect::<String>();
    table(
        insights.periods.iter().enumerate().map(|(index, (added, removed))| {
            let (from, to) = insights.period(index);
            [format!("{} a {}", day(from), day(to)), format!("+{added}"), format!("-{removed}")]
        }),
        "",
    )?;
    title("Contribuidores nos últimos 360 dias")?;
    table(
        insights.contributors.iter().map(|c| {
            [c.commits.to_string(), format!("+{}", c.added), format!("-{}", c.removed), c.name.clone()]
        }),
        "Nenhum commit no período.",
    )?;
    title("Commits por dia da semana e hora")?;
    let days = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];
    let clock = std::iter::once("   ".to_owned()).chain((0..24).map(|hour| format!("{hour:>3}")));
    writeln!(io::stdout(), "{}", clock.collect::<String>())?;
    for (day, hours) in days.iter().zip(&insights.hours) {
        let cells = hours.iter().map(|n| if *n == 0 { "  .".into() } else { format!("{n:>3}") });
        writeln!(io::stdout(), "{day}{}", cells.collect::<String>())?;
    }
    title("Arquivos que mais mudam")?;
    let counted = |(name, n): &(String, usize)| [n.to_string(), name.clone()];
    table(insights.touched.iter().map(counted), "Nenhum arquivo mudou no período.")?;
    title("Arquivos por extensão")?;
    let named = |name: &str| if name.is_empty() { "sem extensão".into() } else { format!(".{name}") };
    table(insights.extensions.iter().map(|(name, n)| [n.to_string(), named(name)]), "Nenhum arquivo.")
}

fn print_stashes(repository: &GitRepository) -> Result<()> {
    table(repository.stashes()?.into_iter().map(|s| [s.name, date(s.date), s.message]), "Nenhum stash.")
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
