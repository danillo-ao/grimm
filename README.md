<p align="center">
  <img src="assets/icon.png" alt="Ícone do Grimm" width="128" height="128">
</p>

<h1 align="center">GRIMM</h1>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/acronym-dark.svg">
    <img src="docs/images/acronym-light.svg" alt="Git Review, Integration &amp; Merge Manager" width="415">
  </picture>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-c41c2c" alt="macOS, Windows e Linux">
  <img src="https://img.shields.io/badge/Git-2.31%2B-F05032?logo=git&logoColor=white" alt="Git 2.31 ou mais novo">
  <img src="https://img.shields.io/badge/Rust-1.96%2B-000000?logo=rust" alt="Rust 1.96 ou mais novo">
</p>

**Grimm** é um app desktop e uma CLI para acompanhar repositórios Git e resolver conflitos de merge. Ele mostra a árvore de commits, compara branches, analisa o histórico, guarda e aplica stashes e resolve conflitos em **três painéis, como no IntelliJ**. Você mantém vários projetos abertos e atua em um por vez. O app e a CLI usam o mesmo núcleo, a mesma lista de projetos e as mesmas configurações.

![Editor de merge do Grimm com conflitos entre a main e outra branch](docs/screenshots/merge.webp)

## Instalação

Baixe a versão mais recente na [página de Releases](https://github.com/danillo-ao/grimm/releases/latest). Por enquanto, ela só traz os arquivos de macOS com Apple Silicon. Nos outros sistemas, [gere o instalador a partir do código](#a-partir-do-código).

| Arquivo | O que é |
| --- | --- |
| `Grimm_<versão>_aarch64.dmg` | O app, que já traz o comando `grimm` |
| `grimm-cli_<versão>_aarch64-apple-darwin.tar.gz` | Só o comando `grimm`, para quem não quer o app |

O Grimm precisa do Git 2.31 ou mais novo. O [GitHub CLI](https://cli.github.com) (`gh`) é opcional: só a conexão com a conta do GitHub precisa dele.

### App no macOS

1. Abra o `.dmg` e arraste o **Grimm** para **Aplicações**.
2. Abra o Grimm. A partir da versão 0.1.1, ele é assinado e notarizado pela Apple. Se o macOS bloquear a 0.1.0, abra **Ajustes do Sistema → Privacidade e Segurança** e clique em **Abrir mesmo assim**.
3. Para usar o Grimm também no terminal, abra **Configurações → Linha de comando** e clique em **Instalar**.

O app avisa quando há versão nova, e **Configurações** baixa o instalador dela. No terminal, `grimm update` diz se há uma.

### Comando `grimm`

O app instala e remove o comando em **Configurações → Linha de comando**. A exceção é o `.deb`, que já o instala junto com o app.

| Sistema | Onde o comando fica | Ao atualizar o app |
| --- | --- | --- |
| macOS | `/usr/local/bin`; o sistema pode pedir a senha de administrador | Acompanha a versão nova |
| Windows | `%LOCALAPPDATA%\Microsoft\WindowsApps` | Clique em **Substituir** |
| Linux, `.AppImage` | `~/.local/bin` | Clique em **Substituir** |
| Linux, `.deb` | `/usr/bin`, já instalado pelo pacote | O pacote atualiza |

Se já existir outro `grimm` no lugar, o app pergunta antes de substituí-lo. Desinstalar o app não remove o comando instalado por Configurações: remova-o antes.

Para ter só o comando no macOS, sem o app, baixe o `.tar.gz` e rode na pasta dele:

```bash
tar -xzf grimm-cli_*_aarch64-apple-darwin.tar.gz
sudo mkdir -p /usr/local/bin
sudo mv grimm /usr/local/bin/
```

### A partir do código

Você também precisa do [Rust](https://rustup.rs) 1.96 ou mais novo e do `make`. No Windows, rode os comandos pelo Git Bash.

```bash
git clone https://github.com/danillo-ao/grimm.git
cd grimm
make build
```

O instalador do seu sistema fica em `dist/<versão>/`:

| Sistema | Instalador |
| --- | --- |
| macOS | `.dmg`, que serve só para a sua máquina, sem a [assinatura](specs/SPEC-0022-assinatura-no-macos.md) |
| Windows | `-setup.exe`, sem assinatura: se o SmartScreen aparecer, clique em **Mais informações → Executar assim mesmo** |
| Linux | `.deb` ou `.AppImage` |

Para instalar só o comando `grimm`, use `make cli` no lugar de `make build`.

## Primeiros passos

No app, escolha **Abrir projeto** no seletor do topo da lateral. No terminal:

```bash
grimm open ~/projetos/loja
```

Abrir uma subpasta também funciona: o Grimm encontra a raiz do repositório. O projeto aberto passa a ser o **ativo**, e todos os outros comandos e telas agem só nele. Para trocar, use o seletor ou `grimm use <nome>`.

Quando um merge, rebase, cherry-pick ou revert parar em conflito:

1. Abra a seção **Conflitos** e clique em **Resolver**, ou rode `grimm conflicts` e `grimm resolve <arquivo>`.
2. Decida cada trecho e aplique o resultado.
3. Conclua a operação no app ou com `grimm continue`.

## Funcionalidades

### Conflitos de merge

- Três painéis com destaque de sintaxe e rolagem sincronizada: o nosso lado, o resultado editável e o lado deles.
- Aceita, ignora ou combina cada trecho, com desfazer para tudo.
- Aplica de uma vez o que não conflita e, quando você pede, combina os conflitos simples, em que os lados mudaram palavras diferentes.
- Ignora diferenças de espaço, recolhe trechos iguais e compara quaisquer duas versões lado a lado.
- Mostra os commits de cada lado que mudaram o arquivo.
- Binários e arquivos excluídos se resolvem escolhendo um lado.

| Atalho | Ação |
| --- | --- |
| `F7` e `Shift+F7` | Próxima pendência e anterior |
| `Ctrl/Cmd+Z` | Desfaz, inclusive aceitar e ignorar |
| `Ctrl/Cmd+Enter` | Aplica o resultado |

### Árvore de commits

- Desenha os commits de todas as branches e tags, com as linhas de onde cada branch nasceu e se juntou.
- Clique em um commit para ver a mensagem, os arquivos e o diff.
- O mesmo commit tem a mesma cor de hash em todas as listas.

![Árvore de commits com branches e merges](docs/screenshots/arvore.webp)

### Branches

- Separa as branches em ativas, antigas (sem commit há mais de 90 dias) e remotas.
- Mostra quantos commits cada uma está atrás e à frente da branch padrão, e a distância até o upstream.
- Compara uma branch com a padrão ou com o upstream, como em um pull request.
- Busca as novidades dos remotes sem alterar suas branches locais nem seus arquivos.

![Lista de branches com a distância até a branch padrão](docs/screenshots/branches.webp)

### Resumo e Análises

- **Resumo:** commits das últimas 12 semanas, autores, idade das branches e alterações por tipo.
- **Análises:** linhas por período, contribuidores, dias e horários de trabalho, arquivos que mais mudam e extensões, com os dados dos últimos 360 dias.

![Resumo do projeto em gráficos](docs/screenshots/resumo.webp)

![Análises do histórico do projeto](docs/screenshots/analises.webp)

### Outras seções

| Seção | O que faz |
| --- | --- |
| Alterações | Separa o que está no índice, na pasta e sem rastreio, mostra o diff de cada arquivo e põe ou tira do índice |
| Commits, Tags e Remotes | Listas com busca; commits e tags abrem os detalhes do commit |
| Stashes | Guarda, aplica, aplica e remove, exclui ou cria uma branch a partir do stash |
| Perfil do GitHub | Contribuições e repositórios da conta conectada. Só aparece com a conta conectada |
| Configurações | Comportamento do app e da CLI, instalação do comando `grimm`, atualizações e conta do GitHub |

## Linha de comando

| Comando | O que faz |
| --- | --- |
| `grimm open [pasta]` | Abre um projeto e o torna ativo |
| `grimm projects` | Lista os projetos abertos |
| `grimm use <projeto>` | Troca o projeto ativo |
| `grimm close <projeto>` | Tira da lista, sem apagar nada do disco |
| `grimm status` | HEAD e arquivos alterados |
| `grimm branches`, `commits`, `tags`, `remotes`, `stashes` | Listam cada elemento |
| `grimm tree [-n 50]` | Desenha a árvore de commits |
| `grimm show <commit>` | Mensagem e arquivos de um commit |
| `grimm compare <branch> [base]` | Compara com a branch padrão ou com outra |
| `grimm insights` | Análises do histórico |
| `grimm fetch` | Busca as novidades dos remotes |
| `grimm stash save`, `apply`, `pop`, `branch`, `drop` | Ações de stash |
| `grimm conflicts` | Lista os arquivos em conflito |
| `grimm resolve <arquivo>` | Pergunta trecho a trecho, ou use `--ours`, `--theirs` ou `--as-is` |
| `grimm continue` | Conclui o merge, rebase, cherry-pick ou revert |
| `grimm config` | Mostra as opções da CLI; `--commits` e `--whitespace` as mudam |
| `grimm update` | Diz se há versão nova |

`grimm help <comando>` mostra todas as opções.

## Como funciona

```mermaid
flowchart LR
    CLI[CLI<br/>grimm] --> CORE
    APP[App desktop<br/>egui] --> CORE
    CORE[Núcleo<br/>grimm-core]
    CORE --> GIT[git] --> REPO[(Projeto ativo)]
    CORE --> CONF[(Projetos e<br/>configurações)]
    CORE -. conta e perfil .-> GH[gh]
    CORE -. versão nova .-> CURL[curl]
```

O Grimm chama o `git` instalado no sistema. Por isso a sua configuração, os hooks, a assinatura de commits, os filtros e o LFS funcionam como no terminal.

## Princípios

| Princípio | Significado |
| --- | --- |
| Um projeto por vez | Vários ficam abertos, mas toda ação atinge só o projeto ativo. |
| Nada é sobrescrito sem aviso | O editor não grava sobre um arquivo que mudou depois de ter sido lido. |
| Credenciais protegidas | Usuário e senha embutidos na URL de um remote nunca aparecem, e o token do GitHub fica com o `gh`. |
| Regra no núcleo | O app e a CLI só traduzem entrada e saída, e por isso se comportam igual. |
| Spec antes de código | Todo comportamento nasce de uma spec. Specs na `main` são imutáveis. |

## Limitações conhecidas

- Não faz `pull`, `push` nem commits avulsos, e não cria, troca ou exclui branches, fora a criada a partir de um stash.
- Não inicia nem aborta um merge. Ele entra quando a operação para em conflito.
- Aceita uma conta do GitHub por vez, sem GitHub Enterprise.
- O app tem só tema escuro.
- Ainda falta a conferência manual do app no Windows e no Linux, e a da instalação do comando nos três sistemas.

## Desenvolvimento

| Comando | O que faz |
| --- | --- |
| `make dev` | Compila a CLI e roda o app a partir do código |
| `make cli` | Instala a CLI a partir do código, sem o app |
| `make test` | Testes do núcleo, da CLI e do app |
| `make check` | Testes, `clippy` e formatação |
| `make build` | Gera em `dist/<versão>/` o instalador deste sistema, que leva a CLI, e a CLI avulsa |
| `make release` | Publica os arquivos deste sistema na release da versão atual |

`make help` lista todos os comandos. Cada sistema gera os próprios arquivos: rode `make release` em uma máquina e depois nas outras, no mesmo commit, e tudo vai para a mesma release. As regras estão na [SPEC-0005](specs/SPEC-0005-build-e-release.md), na [SPEC-0021](specs/SPEC-0021-releases-no-repositorio.md) e na [SPEC-0022](specs/SPEC-0022-assinatura-no-macos.md).

No macOS, estas variáveis fazem o `make build` assinar e notarizar. O `make release` exige as duas:

```bash
export GRIMM_SIGN_IDENTITY="Developer ID Application: Nome (TEAMID)"
export GRIMM_NOTARY_PROFILE=grimm-notary
```

O perfil é criado uma vez, com `xcrun notarytool store-credentials grimm-notary`. Sem as variáveis, o build serve só para a sua máquina.

## Documentação

| Documento | Conteúdo |
| --- | --- |
| [specs/](specs/README.md) | Índice e status das specs |
| [docs/adr/](docs/adr/README.md) | Decisões de arquitetura |
| [docs/glossario.md](docs/glossario.md) | Vocabulário do projeto |
| [DESIGN.md](DESIGN.md) | Decisões de design do app |

## Estrutura do repositório

```
grimm/
├── crates/grimm-core/  # núcleo: domínio, casos de uso e acesso ao Git
├── apps/cli/           # comando grimm
├── apps/desktop/       # app desktop em Rust (egui)
├── specs/              # specs (fonte da verdade do comportamento)
├── docs/               # ADRs, glossário e telas
└── assets/             # marca
```

## Contribuindo

Leia as [specs](specs/README.md) antes de mudar qualquer comportamento: sem spec para a mudança, escreva a spec primeiro. Todo critério de aceite tem um teste que cita o id dele, fora os de verificação manual. Rode `make check` antes de enviar.
