# SPEC-0001: Projetos abertos e projeto ativo

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Workspace |
| Criada em | 2026-12-29 |

## Objetivo

A pessoa mantém vários projetos Git abertos e escolhe em qual o Grimm atua. CLI e desktop compartilham a mesma lista.

## Domínio

Agregado `Workspace`: lista de `Project` (nome e raiz do repositório) e o caminho do projeto ativo.

- Um projeto é identificado pela raiz do repositório; não há dois com a mesma raiz.
- Há no máximo um projeto ativo, e ele sempre está na lista.

## Casos de uso

| Caso de uso | CLI | Efeito |
|---|---|---|
| Abrir | `grimm open [pasta]` | Resolve a raiz do repositório, inclui na lista e ativa |
| Listar | `grimm projects` | Mostra os projetos, o ativo e os que sumiram do disco |
| Selecionar | `grimm use <nome ou pasta>` | Torna o projeto ativo |
| Fechar | `grimm close <nome ou pasta>` | Tira da lista; nada é apagado do disco |

## Persistência

`workspace.json` na pasta de configuração do sistema (`GRIMM_CONFIG_DIR` sobrepõe). A escrita é atômica e protegida por trava entre processos.

## Critérios de aceite

- **CA-01**: abrir uma subpasta de um repositório inclui a raiz dele e a torna ativa.
- **CA-02**: abrir de novo um projeto já aberto não duplica a entrada, só a ativa.
- **CA-03**: abrir uma pasta fora de um repositório falha e não altera a lista.
- **CA-04**: selecionar outro projeto deixa exatamente um ativo.
- **CA-05**: fechar o projeto ativo deixa o Grimm sem projeto ativo; fechar outro mantém o ativo.
- **CA-06**: um nome que serve a dois projetos é recusado, pedindo a pasta.
- **CA-07**: um `workspace.json` corrompido gera erro e nunca é sobrescrito.
