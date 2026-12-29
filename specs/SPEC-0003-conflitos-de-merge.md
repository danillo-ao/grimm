# SPEC-0003: Resolver conflitos de merge

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Merge |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0001 |

## Objetivo

Listar os arquivos em conflito do projeto ativo, resolver cada um e concluir a operação, seja merge, rebase, cherry-pick ou revert.

## Fora de escopo

Iniciar ou abortar um merge; destaque de palavras dentro da linha; resolução automática de conflitos simples.

## Domínio

- `ConflictedFile`: caminho e o estado de cada lado (modificado, adicionado, excluído, ausente).
- `MergeDocument`: as três versões (base, nosso, deles) e os `Chunk`s, em ordem e sem sobreposição. Entre dois chunks há sempre uma linha inalterada.
- `ChunkKind`: `Ours` e `Theirs` (só um lado mudou), `Both` (os dois mudaram igual) e `Conflict`.
- `Operation`: merge, rebase, cherry-pick ou revert. No rebase, "nosso" é a branch de destino: a interface mostra o nome da branch, não só "nosso" e "deles".

## Casos de uso

| Caso de uso | CLI | Efeito |
|---|---|---|
| Listar | `grimm conflicts` | Operação em curso, arquivos e estado de cada lado |
| Resolver trecho a trecho | `grimm resolve <arquivo>` | Aplica o que não conflita e pergunta por conflito: nosso, deles ou ambos |
| Ficar com um lado | `grimm resolve <arquivo> --ours` ou `--theirs` | Versão inteira do lado; se ele excluiu, exclui |
| Usar o arquivo do disco | `grimm resolve <arquivo> --as-is` | Marca como resolvido o que já está na pasta |
| Concluir | `grimm continue` | Cria o commit ou avança a operação |

## Regras de gravação

- O resultado passa pelos filtros do Git (`autocrlf`, `.gitattributes`, LFS) e fica no índice e na pasta.
- A quebra de linha do arquivo (LF ou CRLF) segue a do nosso lado.
- Binários, links simbólicos, submódulos e texto fora de UTF-8 só aceitam a escolha de um lado.

## Critérios de aceite

- **CA-01**: mudanças em trechos distantes viram chunks `Ours` e `Theirs`; no mesmo trecho, `Conflict`; iguais, `Both`.
- **CA-02**: compor escolhendo um lado aplica também as mudanças sem conflito; "ambos" põe nosso antes de deles.
- **CA-03**: a lista mostra modificação contra exclusão com o estado certo de cada lado.
- **CA-04**: gravar tira o arquivo do conflito, com o mesmo conteúdo no índice e na pasta.
- **CA-05**: ficar com o lado que excluiu remove o arquivo; com o outro, mantém.
- **CA-06**: gravar falha sem tocar em nada se o arquivo mudou no disco desde a leitura.
- **CA-07**: CRLF é preservado ao gravar.
- **CA-08**: arquivo binário é recusado no editor e aceito na escolha de lado.
- **CA-09**: concluir é recusado enquanto houver conflito, e cria o commit de merge quando não há.
- **CA-10**: no rebase, os nomes exibidos são os da branch de destino e da branch em rebase.
- **CA-11**: `--as-is` é recusado se o arquivo ainda tem marcadores de conflito.
