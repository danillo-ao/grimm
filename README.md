<img src="assets/icon.png" alt="" width="96">

# Grimm

Git Review, Integration & Merge Manager: CLI e app desktop para macOS, Windows e Linux. Mantém vários projetos abertos, atua em um por vez, lista os elementos do Git e resolve conflitos em três painéis, como no IntelliJ.

## Usar

```sh
grimm open ~/projetos/loja   # abre e ativa
grimm projects               # lista os abertos
grimm use loja               # troca o ativo
grimm status                 # também: branches, commits, tags, remotes, stashes
grimm conflicts              # arquivos em conflito
grimm resolve src/pedido.ts  # trecho a trecho; ou --ours, --theirs, --as-is
grimm continue               # conclui o merge, rebase, cherry-pick ou revert
```

CLI e desktop compartilham a lista de projetos.

## Desenvolver

Precisa de Rust e Git 2.31+. No Windows, rode o `make` pelo Git Bash.

```sh
make dev      # app desktop
make cli      # instala a CLI
make check    # testes, clippy e formatação
make build    # instalador e CLI deste sistema, em dist/<versão>/
make release  # publica na release da versão atual
```

Rode `make release` primeiro em uma máquina e depois em cada uma das outras, no mesmo commit: os arquivos vão para a mesma release.

Mais: [specs](specs/README.md), [decisões](docs/adr/README.md), [glossário](docs/glossario.md) e [design](DESIGN.md).
