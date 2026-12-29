# SPEC-0012: Análises do histórico

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Repository |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0002, SPEC-0009 |

## Objetivo

Responder com os dados do Git às perguntas da aba Insights do GitHub: quem contribui, quanto o código muda, quando se trabalha e onde o projeto mais muda.

## Fora de escopo

Escolher o período, exportar, tráfego e demais números que só o GitHub tem, e linguagens como o GitHub as conta: aqui a conta é por extensão de arquivo.

## Análises

Seção Análises no desktop, depois do Resumo, e `grimm insights` na CLI.

| Análise | O que conta |
|---|---|
| Totais | Commits alcançáveis pelo HEAD em toda a história, e arquivos versionados no HEAD |
| Linhas por período | Linhas adicionadas e removidas em cada um de 12 períodos de 30 dias; o último termina hoje |
| Contribuidores | Commits, linhas adicionadas e removidas de cada autor |
| Dia e hora | Commits por dia da semana e hora, no fuso de quem fez o commit |
| Arquivos que mais mudam | Os 10 arquivos tocados por mais commits |
| Arquivos por extensão | Arquivos versionados no HEAD, por extensão |

- Fora os totais e a extensão, tudo conta os commits alcançáveis pelo HEAD nos últimos 360 dias. Merges ficam de fora, como no GitHub: o que eles trazem já foi contado. Por isso os números podem diferir dos do Resumo.
- Arquivo binário conta como arquivo tocado, sem linhas. Arquivo renomeado conta no nome novo.
- Contribuidores vêm do que tem mais commits para o que tem menos; no empate, por nome. O mesmo vale para arquivos e extensões.
- O desktop mostra os 10 primeiros de cada lista e soma o resto de contribuidores e de extensões em Outros.
- A leitura só acontece quando a seção é aberta: ela percorre o diff de um ano inteiro.

## Critérios de aceite

- **CA-01**: linhas caem no período certo, inclusive nos limites; commit de antes do período ou do futuro fica de fora.
- **CA-02**: contribuidores somam commits e linhas, na ordem descrita.
- **CA-03**: dia e hora usam o fuso do autor, e não o deste computador.
- **CA-04**: arquivos que mais mudam contam commits, inclusive de binários e renomeados.
- **CA-05**: merges não entram nas contas do período.
- **CA-06**: um repositório sem commits tem análises vazias, sem erro.
- **CA-07**: no desktop, a seção mostra as análises do projeto ativo.
