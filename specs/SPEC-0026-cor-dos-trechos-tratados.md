# SPEC-0026: Cor dos trechos tratados

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Merge (desktop) |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0004, SPEC-0019, SPEC-0024 |
| Altera | SPEC-0004 e SPEC-0024 (o trecho tratado mantém a cor do estado, atenuada, em vez de só o contorno neutro) |

## Objetivo

Continuar vendo o que cada trecho era, conflito, modificação, adição ou exclusão, depois de tratado, sem que ele dispute a atenção com o que falta decidir.

## Fora de escopo

Mudar as marcas de aceito e ignorado, o destaque de palavras e a CLI.

## Regras

- O trecho tratado mantém o preenchimento e o contorno na cor do estado, os dois com a mesma opacidade reduzida, nos painéis e na faixa.
- O que falta decidir fica com a cor cheia. Cada lado muda por si, como na SPEC-0024.
- Desfazer e reabrir devolvem a cor cheia, no mesmo quadro e sem animação.

## Critérios de aceite

- **CA-01**: depois de tratado, o conflito continua âmbar, atenuado no preenchimento e no contorno, e nada nele tem a cor cheia; com um só lado tratado, o resultado ainda tem. Substitui o CA-03 da SPEC-0024.
- **CA-02**: desfazer devolve a cor cheia.
