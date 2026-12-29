# SPEC-0017: Lista de tags

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Repository (desktop) |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0002, SPEC-0009, SPEC-0011, SPEC-0014 |
| Altera | SPEC-0014 (Tags deixa de ter colunas) |

## Objetivo

Ler uma tag como no GitHub: o nome primeiro, e o commit e a data logo abaixo dele, sem atravessar a página para juntar as partes.

## Fora de escopo

Criar, excluir ou enviar tags, baixar o código de uma tag, releases, e mudar a CLI.

## Regras

- As tags ficam em uma caixa com contorno, uma por linha, da mais recente para a mais antiga. Não há cabeçalho de colunas.
- Em cima, o nome em destaque e a mensagem. Embaixo, o commit, com o ícone de commit, e a data.
- Quem cede espaço é a mensagem. Um nome longo demais termina em reticências e aparece inteiro ao passar o ponteiro.
- O que já existia continua: buscar por nome e mensagem, selecionar e copiar os textos, a cor do hash (SPEC-0009), o formato da data (SPEC-0014), a linha que clareia sob o ponteiro e o botão que abre o commit (SPEC-0011).

## Critérios de aceite

- **CA-01**: nome e mensagem ficam na linha de cima, commit e data na de baixo, e o commit começa sob o nome.
- **CA-02**: com nome e mensagem longos, nada se sobrepõe nem sai da caixa, e o botão de abrir o commit continua à vista.
- **CA-03**: a busca encontra pelo nome e pela mensagem, e o botão da linha encontrada abre o commit dela.
