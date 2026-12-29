# SPEC-0009: Resumo em gráficos e cores de hash

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Repository (desktop) |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0002, SPEC-0008 |
| Altera | SPEC-0002 (o desktop ganha a seção Resumo, e Branches mostra o commit) |

## Objetivo

Reconhecer o mesmo commit em listas diferentes pela cor do hash, e ver em gráficos o que as listas só mostram linha a linha.

## Fora de escopo

O grafo de commits (as linhas que ligam pais e filhos), gráficos na CLI, escolha de período e exportação.

## Cores de hash

- A cor vem do primeiro dígito hexadecimal do hash: 16 dígitos, 16 cores. Commits com o mesmo primeiro dígito têm a mesma cor; quem identifica o commit continua sendo o texto.
- Vale em todo lugar em que o desktop lista um hash: Commits, Branches, Tags e os detalhes de cada lado do merge.
- Nenhuma das cores é vermelha: carmesim é conflito ou perigo.

## Resumo

Seção do projeto ativo, a primeira da lista depois de Conflitos. Abrir um projeto continua levando a Alterações ou Conflitos.

| Gráfico | O que conta |
|---|---|
| Commits por semana | Commits alcançáveis pelo HEAD nas últimas 12 semanas; a última termina hoje |
| Autores | Quem fez esses mesmos commits: os 5 com mais commits, e o resto somado em Outros |
| Branches por último commit | Locais e remotas, por idade do último commit: até 7 dias, de 8 a 30, de 31 a 90, mais de 90 |
| Alterações por tipo | Cada arquivo alterado uma vez. O estado no índice vale sobre o da pasta |

- Os commits do período são contados todos, sem o limite de 200 da lista.
- Semana é uma janela de sete dias que termina no fim do dia de hoje, no fuso deste computador. Commit com data no futuro não entra.
- Todo valor aparece escrito, e o leitor de tela lê cada barra com o nome e o valor.
- Gráfico sem dados diz isso em texto.

## Critérios de aceite

- **CA-01**: o mesmo commit tem a mesma cor em Commits, Branches e Tags, qualquer que seja o tamanho do hash abreviado.
- **CA-02**: os commits caem na semana certa, inclusive nos limites; os de antes do período e os do futuro ficam de fora.
- **CA-03**: os autores vêm do que tem mais commits para o que tem menos; no empate, por nome.
- **CA-04**: cada branch entra em uma faixa de idade, e cada arquivo alterado em um tipo.
- **CA-05**: um repositório sem commits mostra o Resumo sem erro.
- **CA-06**: o Resumo mostra os números do projeto ativo.
