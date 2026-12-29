<img src="assets/icon.png" alt="" width="96">

# Grimm

Git Review, Integration & Merge Manager: CLI e app desktop para macOS, Windows e Linux. Mantém vários projetos abertos, atua em um por vez, lista os elementos do Git, desenha a árvore de commits, compara branches, analisa o histórico, guarda e aplica stashes e resolve conflitos em três painéis, como no IntelliJ.

## Usar

```sh
grimm open ~/projetos/loja   # abre e ativa
grimm projects               # lista os abertos
grimm use loja               # troca o ativo
grimm status                 # também: branches, commits, tags, remotes, stashes
grimm tree                   # a árvore de commits de todas as branches
grimm show a1b2c3d           # mensagem e arquivos de um commit
grimm fetch                  # busca dos remotes; não altera branches nem arquivos
grimm compare frete          # com a branch padrão, ou com outra
grimm insights               # contribuidores, linhas, horários e arquivos
grimm stash save             # também: apply, pop, branch, drop
grimm conflicts              # arquivos em conflito
grimm resolve src/pedido.ts  # trecho a trecho; ou --ours, --theirs, --as-is
grimm continue               # conclui o merge, rebase, cherry-pick ou revert
grimm config                 # opções da CLI; --commits e --whitespace mudam
grimm update                 # diz se há versão nova
```

CLI e desktop compartilham a lista de projetos e as configurações. No desktop, elas ficam em Configurações, com as atualizações e a conta do GitHub, que precisa do [`gh`](https://cli.github.com). Com ela conectada, a lateral ganha o Perfil do GitHub: contribuições, repositórios e o resto do resumo do perfil.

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
