# SPEC-0010: Ações de stash

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Repository |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0002, SPEC-0003, SPEC-0008 |
| Altera | SPEC-0002 (stashes deixam de ser somente leitura) |

## Objetivo

Guardar alterações em um stash e trazê-las de volta sem sair do Grimm.

## Fora de escopo

Ver o conteúdo de um stash, guardar só alguns arquivos, restaurar o que estava no índice (`--index`) e apagar todos de uma vez.

## Casos de uso

| Ação | CLI | Efeito |
|---|---|---|
| Guardar alterações | `grimm stash save [-m <mensagem>]` | Guarda tudo o que Alterações lista, inclusive arquivos não rastreados, e limpa a pasta |
| Aplicar | `grimm stash apply [stash]` | Traz as alterações e mantém o stash |
| Aplicar e remover | `grimm stash pop [stash]` | Traz as alterações e remove o stash |
| Criar branch | `grimm stash branch <nome> [stash]` | Cria e ativa uma branch no commit em que o stash nasceu, aplica e remove |
| Excluir | `grimm stash drop <stash>` | Apaga o stash |

Na CLI, `[stash]` é o número ou `stash@{n}`, e o padrão é o mais recente. Excluir sempre exige dizer qual.

## Regras

- `stash@{n}` muda de dono quando outro stash entra ou sai. O Grimm guarda o hash do stash listado e procura a referência atual na hora de agir. Se o hash não existe mais, nada é feito.
- Se aplicar gera conflito, o stash continua guardado e os arquivos vão para Conflitos, onde se resolvem como em um merge. Não há operação para concluir depois.
- Sem alterações não há o que guardar.
- No desktop, Excluir pede confirmação e diz qual stash se perde. Depois de aplicar ou criar branch, o desktop mostra Alterações ou, se houver, Conflitos.

## Critérios de aceite

- **CA-01**: guardar limpa a pasta, inclusive de arquivos não rastreados, e aplicar traz tudo de volta.
- **CA-02**: aplicar mantém o stash; aplicar e remover o retira da lista.
- **CA-03**: criar branch ativa a branch nova com as alterações e retira o stash; nome inválido não muda nada.
- **CA-04**: a ação atinge o stash escolhido mesmo que outro tenha entrado depois da leitura; se ele não existe mais, nenhum outro é tocado.
- **CA-05**: conflito ao aplicar e remover mantém o stash e lista os arquivos em conflito.
- **CA-06**: guardar sem alterações falha com uma mensagem e não cria stash.
- **CA-07**: no desktop, Excluir só apaga depois da confirmação.
- **CA-08**: a CLI aceita o número e `stash@{n}`, e recusa um que não existe.
