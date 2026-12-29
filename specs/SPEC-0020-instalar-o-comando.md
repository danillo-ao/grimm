# SPEC-0020: Instalar o comando `grimm` pelo app

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | CLI |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0005, SPEC-0008, SPEC-0013 |
| Altera | SPEC-0005 (o instalador do desktop leva a CLI), SPEC-0013 (instalar a CLI pelo desktop deixa de estar fora de escopo) |

## Objetivo

Quem instalou o app põe o comando `grimm` no terminal, e o tira de lá, em Configurações, sem compilar nem mover arquivos.

## Fora de escopo

Editar o `PATH` da pessoa, autocompletar no shell, instalar o comando sem a pessoa pedir e tirá-lo quando o app é desinstalado.

## Regras

O instalador do desktop leva a CLI da mesma versão, ao lado do executável do app.

| Sistema | Onde o comando fica | Como |
|---|---|---|
| macOS | `/usr/local/bin` | atalho para a CLI dentro do app, que acompanha as atualizações dele |
| Windows | `%LOCALAPPDATA%\Microsoft\WindowsApps` | cópia |
| Linux, `.AppImage` | `~/.local/bin` | cópia |
| Linux, `.deb` | `/usr/bin` | o próprio pacote instala; o app só informa |

- Fica em Configurações, na primeira linha de Linha de comando, que diz a situação e o caminho.
- Se a pasta do macOS for do administrador, quem pede a senha é o macOS. O Grimm não a vê, e desistir dela não é falha.
- Um `grimm` que não é o deste app, seja de outra versão ou de outro programa, só é trocado depois da confirmação, e nunca é removido.
- Por ser cópia, no Windows e no `.AppImage` o comando fica na versão antiga quando o app é atualizado. A linha passa a oferecer Substituir.
- Remover pede confirmação e não mexe nas configurações nem nos projetos.
- Se a pasta não estiver no `PATH`, a linha avisa.
- O macOS abre de um lugar temporário o app que não foi movido para Aplicações. Dali o comando não é instalado, porque o atalho deixaria de funcionar.

## Critérios de aceite

- **CA-01**: instalar deixa o comando no lugar, inclusive quando a pasta ainda não existe, e remover o tira de lá.
- **CA-02**: um `grimm` que não é o deste app continua intacto ao instalar sem confirmação e ao remover; confirmada, a troca acontece.
- **CA-03**: um app sem a CLI ao lado, ou aberto de um lugar temporário, não instala nada e diz por quê.
- **CA-04**: a CLI que o pacote do sistema instalou é reconhecida e não pode ser removida pelo app.
- **CA-05**: Configurações mostra a situação do comando, instala com um clique e só remove ou substitui depois da confirmação.
- **CA-06** (*verificação manual*): em cada sistema, instalar o app pelo instalador, instalar o comando e rodar `grimm --version` em um terminal novo; no macOS, também com a senha de administrador e desistindo dela.
