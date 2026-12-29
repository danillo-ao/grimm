# SPEC-0008: Desktop nativo em Rust

| Campo | Valor |
|---|---|
| Status | Aprovada |
| Contexto | Desktop |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0001 a SPEC-0007 |
| Altera | SPEC-0005 e SPEC-0006 (ferramenta e caminhos do instalador), SPEC-0007 (onde ficam os ajustes) |

## Objetivo

O app desktop deixa de usar Tauri, WebView e JavaScript e passa a ser um binário Rust, sem mudar o que a pessoa faz nele. A decisão está na [ADR 0004](../docs/adr/0004-desktop-em-rust-com-egui.md).

## Regras

- O comportamento das SPEC-0001 a 0004 e 0007 continua valendo, com os mesmos textos e atalhos. Os critérios de aceite do editor agora são testados em Rust.
- Nenhuma leitura ou gravação do Git trava a janela.
- Uma resposta que chega depois de um pedido mais novo é descartada.
- Fechar a janela, `Cmd+Q` no macOS e Cancelar passam pela mesma confirmação quando há resolução não aplicada, mesmo com a janela coberta ou minimizada. Limite conhecido: Encerrar pelo Dock e desligar o Mac terminam o processo sem perguntar.
- Teclas mortas e IME funcionam no resultado: `´` e `a` escrevem `á`.
- Os ajustes do merge ficam na pasta de dados do app neste computador. Os guardados pela versão anterior não são migrados.
- Os instaladores continuam sendo os da SPEC-0005, gerados pelo `cargo-packager`. O fundo do `.dmg` passa a morar em `apps/desktop/dmg/`.

## Fora de escopo

Funcionalidades novas, leitura do resultado linha a linha pelo leitor de tela e atualização automática.

## Critérios de aceite

- **CA-01**: abrir um conflito, aceitar um lado e aplicar deixa o arquivo resolvido no índice e na pasta.
- **CA-02**: com resolução não aplicada, voltar ou fechar a janela pede confirmação; sem mudanças, não pede.
- **CA-03**: digitar, apagar, colar e quebrar linha no resultado editam o texto, e desfazer devolve cada passo.
- **CA-04**: a composição de teclas mortas aparece no lugar do cursor e só entra no texto ao ser confirmada.
- **CA-05**: trocar de projeto mostra só dados do projeto ativo.
- **CA-06**: rolar um painel leva os outros ao trecho correspondente no mesmo quadro.
- **CA-07**: `F7`, `Shift+F7` e `Ctrl/Cmd+Enter` funcionam com o foco no resultado ou nos botões.
- **CA-08** (*verificação manual*): o app abre, se move e fecha como um app do sistema no macOS, no Windows e no Linux.
