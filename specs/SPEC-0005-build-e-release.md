# SPEC-0005: Build e release locais

| Campo | Valor |
|---|---|
| Status | Aprovada |
| Contexto | Distribuição |
| Criada em | 2026-12-29 |

## Objetivo

Gerar os instaladores na máquina de cada sistema e publicar tudo na mesma release do GitHub, com o `gh`.

## Regras

- Código em `danillo-ao/grimm`; artefatos em `danillo-ao/grimm-releases` (`RELEASE_REPO` sobrepõe).
- A versão vem de `[workspace.package]` no `Cargo.toml`.
- `make release` roda na `main`, limpa e igual à `origin/main`. A primeira máquina cria a tag `v<versão>` e a release; as seguintes só enviam seus arquivos, e precisam estar no commit da tag.
- Cada máquina envia o instalador do desktop e a CLI:

| Sistema | Onde | Desktop | CLI |
|---|---|---|---|
| macOS | Mac | `.dmg` | `.tar.gz` |
| Windows | máquina Windows, Git Bash | `-setup.exe` (NSIS) | `.tar.gz` |
| Linux | máquina Linux | `.deb` e `.AppImage` | `.tar.gz` |

## Fora de escopo

Assinatura e notarização, atualização automática, CI.

## Critérios de aceite (*verificação manual*)

- **CA-01**: `make build` deixa em `dist/<versão>/` os arquivos do sistema atual, com a versão no nome.
- **CA-02**: `make release` recusa árvore suja, branch diferente da `main` e commit diferente do da tag.
