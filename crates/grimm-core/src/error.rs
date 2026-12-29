use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

/// Messages are shown to the user as they are, in the CLI and in the desktop app.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{} não está em um repositório Git", .0.display())]
    NotARepository(PathBuf),
    #[error("nenhum projeto aberto corresponde a “{0}”")]
    ProjectNotFound(String),
    #[error("mais de um projeto se chama “{0}”; informe a pasta")]
    AmbiguousProject(String),
    #[error("nenhum projeto ativo; abra ou selecione um")]
    NoActiveProject,
    #[error("o projeto ativo mudou em outra janela; recarregue antes de continuar")]
    ActiveProjectChanged,
    #[error("a lista de projetos em {} está corrompida: {reason}", .path.display())]
    CorruptWorkspace { path: PathBuf, reason: String },
    #[error("{0} não está em conflito")]
    NotConflicted(String),
    #[error("{0} mudou desde que foi aberto; reabra o arquivo")]
    StaleConflict(String),
    #[error("{0} não pode ser editado como texto; escolha um dos lados")]
    NotMergeable(String),
    #[error("{0} ainda tem marcadores de conflito")]
    MarkersLeft(String),
    #[error("ainda há {0} arquivo(s) em conflito")]
    ConflictsLeft(usize),
    #[error("nenhuma operação em andamento para concluir")]
    NothingToContinue,
    #[error("não há alterações para guardar")]
    NothingToStash,
    #[error("esse stash não existe mais; recarregue a lista")]
    StashNotFound,
    #[error("o stash foi aplicado com conflitos e continua guardado; resolva os arquivos em conflito")]
    StashConflicts,
    #[error("“{0}” não é um nome de branch válido")]
    InvalidBranchName(String),
    #[error("“{0}” não é um commit nem uma branch deste repositório")]
    RevisionNotFound(String),
    #[error("não há uma branch padrão neste repositório; informe com qual comparar")]
    NoDefaultBranch,
    #[error("este repositório não tem remotes de onde buscar")]
    NoRemotes,
    #[error("o Git não foi encontrado; instale-o e deixe-o no PATH")]
    GitMissing,
    #[error("git {command}: {message}")]
    Git { command: String, message: String },
    #[error("as configurações em {} estão corrompidas: {reason}", .path.display())]
    CorruptSettings { path: PathBuf, reason: String },
    #[error("nenhuma versão do Grimm foi publicada ainda")]
    NoReleases,
    #[error("a versão {0} ainda não tem instalador para este sistema")]
    NoInstaller(String),
    #[error("sem resposta do GitHub: {0}")]
    Network(String),
    #[error("o curl não foi encontrado; instale-o e deixe-o no PATH")]
    CurlMissing,
    #[error("o GitHub CLI (gh) não foi encontrado; instale-o a partir de https://cli.github.com")]
    GhMissing,
    #[error("esta versão do GitHub CLI (gh) é antiga demais; atualize-a")]
    GhOutdated,
    #[error("gh: {0}")]
    Gh(String),
    #[error("esta cópia do Grimm veio sem o comando grimm")]
    CommandMissing,
    #[error("já existe outro grimm em {}", .0.display())]
    CommandTaken(PathBuf),
    #[error("mova o Grimm para a pasta Aplicações e abra-o de lá antes de instalar o comando")]
    TemporaryApp,
    #[error("{0}")]
    Io(#[from] std::io::Error),
}
