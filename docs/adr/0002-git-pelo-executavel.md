# 0002: Git pelo executável do sistema

**Contexto.** As opções eram libgit2, gitoxide ou o `git` instalado.

**Decisão.** Chamar o `git` do sistema, sempre com formatos estáveis para máquina (`--porcelain=v2 -z`, `--format`).

**Consequências.** Configuração, hooks, assinatura, filtros e LFS funcionam como no terminal. Exige Git 2.31 ou mais novo no `PATH`.
