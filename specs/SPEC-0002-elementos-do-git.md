# SPEC-0002: Listar os elementos do Git

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Repository |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0001 |

## Objetivo

Ver os principais elementos do projeto ativo: alterações, branches, commits, tags, remotes e stashes. Somente leitura.

## Fora de escopo

Criar, apagar ou trocar elementos; ver o diff de um commit; worktrees e submódulos.

## Casos de uso

| Elemento | CLI | O que mostra |
|---|---|---|
| Alterações | `grimm status` | HEAD, arquivo, estado no índice e na pasta |
| Branches | `grimm branches` | locais e remotas, atual, upstream, à frente e atrás |
| Commits | `grimm commits [-n 50]` | hash, assunto, autor, data, referências |
| Tags | `grimm tags` | nome, commit, data |
| Remotes | `grimm remotes` | nome e URL |
| Stashes | `grimm stashes` | referência, mensagem, data |

No desktop, cada elemento é uma seção com contagem, busca por texto e os estados carregando, vazio e erro. Os 200 commits mais recentes são carregados. A janela recarrega ao ganhar foco.

## Critérios de aceite

- **CA-01**: alterações distinguem índice e pasta, e preservam nomes com espaço, acento e renomeação.
- **CA-02**: branches informam a atual, o upstream e a distância até ele.
- **CA-03**: commits vêm do mais recente para o mais antigo, no limite pedido.
- **CA-04**: tags anotadas apontam para o commit, não para o objeto da tag.
- **CA-05**: usuário e senha embutidos na URL de um remote não aparecem.
- **CA-06**: stashes são listados do mais recente para o mais antigo.
- **CA-07**: um repositório sem commits é listado sem erro.
