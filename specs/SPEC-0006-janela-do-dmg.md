# SPEC-0006: Janela de instalação do macOS

| Campo | Valor |
|---|---|
| Status | Aprovada |
| Contexto | Distribuição |
| Criada em | 2026-12-29 |

## Objetivo

O `.dmg` da [SPEC-0005](SPEC-0005-build-e-release.md) abre com a identidade do Grimm e mostra, sem explicação longa, que instalar é arrastar.

## Regras

- A janela é um merge: o Grimm à esquerda, a pasta Applications à direita e a faixa que leva um ao outro, com o ícone de aceitar.
- O fundo sai de `apps/desktop/src-tauri/dmg/background.html`, com as cores e a fonte de `tokens.css`. `make background` gera o `background.tiff`, em 1x e 2x, que fica versionado.
- Quem escolhe a cor dos rótulos, preto ou branco, é o Finder; o `.dmg` não controla. Por isso eles ficam sobre um meio-tom com contraste de pelo menos 4,5:1 com as duas cores.
- O conteúdo cabe nos 350 pontos de cima: a barra de abas do Finder, quando ligada, cobre o resto.

## Fora de escopo

Instalador do Windows, pacotes do Linux e licença exibida ao abrir o `.dmg`.

## Critérios de aceite (*verificação manual*)

- **CA-01**: o `.dmg` gerado abre com o fundo do Grimm, o app e a pasta Applications alinhados à faixa.
- **CA-02**: os dois rótulos são legíveis no tema claro e no escuro.
- **CA-03**: o fundo fica nítido em tela Retina.
