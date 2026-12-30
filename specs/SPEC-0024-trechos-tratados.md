# SPEC-0024: Trechos já tratados no editor de merge

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Merge |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0004, SPEC-0007, SPEC-0019 |
| Altera | SPEC-0004 (o chunk tratado perde a cor do estado e diz o que foi feito com cada lado) |

## Objetivo

Separar de relance o que já foi tratado do que falta decidir, e ver o que foi feito com cada lado sem comparar os textos.

## Fora de escopo

Reabrir pela marca (continua no menu de contexto e na barra), animar a mudança de estado, e mudar a CLI.

## Regras

- O contorno de um trecho tratado é neutro, nos painéis e na faixa. Âmbar, azul, verde e cinza preenchido ficam só no que falta decidir.
- No lugar dos botões fica uma marca com o que foi feito com aquele lado: **Aceito** (círculo com tique, em destaque) ou **Ignorado** (círculo com traço, em segundo plano). O círculo separa a marca, que é estado, dos botões, que são ações.
- A palavra aparece ao passar o ponteiro, e o leitor de tela lê a marca com o trecho e o lado: "Aceito: conflito 2, de main".
- Cada lado muda por si: em um conflito com um lado tratado, o resultado e o outro lado continuam pendentes.
- Um lado está aceito quando o texto dele entrou no resultado por uma ação. Combinar os dois lados aceita os dois, e a mudança igual nos dois lados também. Ficar só com um lado, ou aceitar tudo de um lado, ignora o outro.
- Desfazer e reabrir devolvem a cor e os botões.
- A marca entra no mesmo quadro, sem animação, e nada muda de tamanho nem de lugar.

## Critérios de aceite

- **CA-01**: aceitar, ficar só com um lado, combinar, aceitar tudo de um lado e reabrir deixam cada lado como aceito ou não, conforme as regras.
- **CA-02**: a marca de cada lado diz o que foi feito com ele, e some ao desfazer.
- **CA-03**: depois de tratado, nenhum contorno do conflito é âmbar; com um só lado tratado, o resultado ainda é.
