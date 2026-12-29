# SPEC-0015: Seletor de projetos no desktop

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Workspace (desktop) |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0001, SPEC-0008 |
| Altera | SPEC-0008 (a lista de projetos sai da lateral e passa a abrir de um seletor) |

## Objetivo

A pessoa vê em qual projeto está e troca para outro rápido, tenha dois ou trinta abertos. A lateral fica para as seções do projeto ativo.

## Fora de escopo

Mudanças na CLI, no núcleo e no `workspace.json`; reordenar, fixar ou renomear projetos; atalho global para abrir o seletor; ler branch ou estado dos projetos que não estão ativos.

## Seletor

- Fica no topo da lateral e mostra o nome do projeto ativo. Se outro projeto aberto tem o mesmo nome, mostra também a pasta que os distingue.
- Abre a lista com a busca já em foco. Setas percorrem, Enter escolhe, Esc fecha.
- A lista termina em "Abrir projeto", que escolhe uma pasta.

## Lista

- Os projetos aparecem agrupados pela pasta em que estão, escrita uma vez por grupo. Quando ela não cabe, some o começo, nunca o fim.
- A ordem é a de abertura, para os grupos e dentro deles.
- O ativo tem uma marca; o que sumiu do disco diz "Pasta não encontrada".
- A busca procura no nome. Se nenhum nome serve, procura no caminho.
- Fechar fica na linha do projeto e aparece com o ponteiro ou com o teclado. A lista continua aberta.
- Fechar um projeto que não é o ativo não muda a seção nem a busca da página.

Sem projeto ativo, a mesma lista aparece na página, para escolher sem abrir o seletor.

## Critérios de aceite

- **CA-01**: o seletor diz qual é o projeto ativo e, com nomes repetidos, a pasta dele.
- **CA-02**: a lista agrupa por pasta e mantém a ordem de abertura.
- **CA-03**: a busca prefere o nome ao caminho e ignora maiúsculas.
- **CA-04**: só com o teclado, buscar e apertar Enter ativa o projeto encontrado e fecha a lista; setas mudam o escolhido.
- **CA-05**: fechar outro projeto mantém a lista aberta, o ativo e a seção em que a pessoa está.
- **CA-06**: sem projeto ativo, a página mostra os projetos abertos e escolher um deles o ativa.
