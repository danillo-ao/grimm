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
    #[error("o Git não foi encontrado; instale-o e deixe-o no PATH")]
    GitMissing,
    #[error("git {command}: {message}")]
    Git { command: String, message: String },
    #[error("{0}")]
    Io(#[from] std::io::Error),
}
