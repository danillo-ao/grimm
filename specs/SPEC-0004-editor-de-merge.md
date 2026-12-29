# SPEC-0004: Editor de merge em três painéis

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Merge (desktop) |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0003 |

## Objetivo

Resolver um arquivo no desktop com a mesma mecânica do editor de merge do IntelliJ.

## Interface

- Três painéis: nosso lado (leitura), **resultado** (editável, começa na base) e o lado deles (leitura), com destaque de sintaxe e rolagem sincronizada por chunk.
- Entre os painéis, faixas ligam cada chunk ao trecho correspondente do resultado, com os botões aceitar e ignorar.
- Cores: conflito em carmesim, modificação em azul, adição em verde, exclusão em cinza. Chunk tratado fica só com o contorno.
- Barra: aplicar mudanças sem conflito (da esquerda, todas, da direita), mudança anterior e próxima, contagem do que falta.
- Rodapé: aceitar todo o lado esquerdo, todo o direito, cancelar e aplicar.
- Atalhos: `F7` e `Shift+F7` navegam; `Ctrl/Cmd+Z` desfaz, inclusive aceitar e ignorar; `Ctrl/Cmd+Enter` aplica.

## Regras

- Um chunk de um lado só se resolve ao aceitar ou ignorar esse lado. Um conflito se resolve quando os dois lados foram tratados.
- Aceitar o segundo lado de um conflito acrescenta o texto abaixo do primeiro já aceito.
- Aplicar com pendências, ou sair com edições, pede confirmação.

## Critérios de aceite

- **CA-01**: aceitar um lado substitui o trecho do resultado pelo dele.
- **CA-02**: aceitar os dois lados de um conflito deixa os dois textos, na ordem em que foram aceitos.
- **CA-03**: ignorar os dois lados mantém a base e resolve o chunk.
- **CA-04**: aplicar as mudanças sem conflito não toca nos conflitos.
- **CA-05**: editar o resultado à mão desloca os chunks seguintes sem perder a correspondência.
- **CA-06**: desfazer devolve o texto e o estado do chunk.
- **CA-07**: inserção e exclusão funcionam no começo e no fim do arquivo, com ou sem quebra de linha final.
- **CA-08** (*verificação manual*): rolar um painel mantém os outros no trecho correspondente.
