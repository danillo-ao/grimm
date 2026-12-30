# SPEC-0025: Destaque de palavras no merge

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Merge |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0004, SPEC-0007, SPEC-0019 |
| Altera | SPEC-0007 (o que o destaque de palavras cobre e como ele aparece) |

## Objetivo

Achar de relance a palavra que mudou dentro de uma linha marcada, sem que o destaque se confunda com a faixa.

## Fora de escopo

Marcar no resultado o ponto onde um lado inseriu palavras, mudar como as palavras são comparadas, e destacar palavras no diff de um commit.

## Regras

- A palavra diferente fica em uma caixa arredondada, com fundo próprio e contorno na cor do estado, mais suave que a borda da faixa. O contorno substitui o sublinhado.
- A caixa é mais baixa que a linha: não toca as bordas da faixa nem a caixa da linha de cima ou de baixo.
- O espaço que só acompanha uma palavra fica fora da caixa. Quando o que mudou é o próprio espaço, ele continua marcado, conforme a política de espaços.
- No resultado, trechos que se sobrepõem ou se encostam, porque os dois lados mudaram a mesma palavra ou vizinhas, viram uma caixa só.
- Vale para o editor e para Comparar. Sem animação.

## Critérios de aceite

- **CA-01**: o espaço em volta de uma palavra inserida, excluída ou trocada não é marcado; uma mudança só de espaço é.
- **CA-02**: trechos que se sobrepõem ou se encostam na mesma linha viram um só, e trechos separados continuam separados.
- **CA-03**: a caixa fica dentro da linha, com folga em cima e embaixo.
- **CA-04** (*verificação manual*): a borda da faixa aparece inteira sobre e sob a palavra marcada.
