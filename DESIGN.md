# Design do Grimm

Tela de trabalho, não página de marketing: densa, escura, familiar para quem usa um cliente Git ou o IntelliJ.

## Identidade

- A marca é o ícone de `assets/`: preto, carmesim e creme. A tela usa as três cores em outra proporção: quase tudo tinta, texto em creme, um fio de carmesim.
- **Superfície não tem matiz visível.** Os neutros são tinta (croma até 0,002). Um tom vinho em todas as superfícies soma e deixa a tela inteira vermelha.
- **Carmesim só significa conflito ou perigo**, e fica em ícone, número, texto curto e contorno. Fora disso, o único vermelho é o emblema. A ação principal é creme, para nunca disputar com um conflito.
- Área grande de conflito usa `CONFLICT_FILL`, escuro e pouco saturado; quem chama a atenção é o contorno `CRIMSON`. Botão de perigo usa `CRIMSON_DEEP`.
- Azul, verde e cinza são modificação, adição e exclusão, como no IntelliJ. Os preenchimentos têm peso parecido entre si.
- A sintaxe não usa vermelho nem salmão: em um conflito, eles se confundem com o estado.

## Tipografia

IBM Plex Sans na interface, JetBrains Mono em código, caminhos e hashes. Sem ligaduras: em um merge, `=>` precisa aparecer como foi escrito. O egui não desliga ligadura, então as fontes em `apps/desktop/assets/fonts/` vêm sem a tabela `GSUB`.

## Merge

A assinatura do produto são as faixas que ligam cada mudança ao lugar dela no resultado. Preenchida: falta decidir. Só o contorno: tratada. Os botões ficam nas faixas, com o aceitar do lado do resultado.

- **Barra em duas linhas**: o arquivo em cima, as ferramentas embaixo. À esquerda o que muda o resultado, à direita o que muda a visualização, como no IntelliJ.
- **Palavra diferente** usa `CONFLICT_WORD` ou `MODIFIED_WORD` e um sublinhado da cor do estado, para não depender só do tom do fundo.
- **Trecho recolhido** é uma linha neutra com a contagem. Sem cor de estado: ali não há nada a decidir.
- **Menu e ajustes** abrem sobre a tela, com o clique direito dando as mesmas ações das faixas para uma seleção inteira.

## Movimento

| Onde | O quê | Por quê |
|---|---|---|
| Botões | o fundo muda no mesmo quadro, sem transição | resposta ao clique |
| Diálogo | entrada por opacidade, 200 ms, desaceleração forte | é raro e interrompe |

Não animar: troca de seção ou de projeto, `F7`, aceitar e ignorar, faixas, rolagem, menus e trechos recolhidos. São ações repetidas o dia todo, muitas pelo teclado. Nada muda de tamanho nem de lugar.

## Regras

- Token para toda cor, fonte e espaçamento (`apps/desktop/src/tokens.rs`).
- Toda lista tem os estados carregando, vazio, erro e cheio.
- Ação que apaga ou descarta pede confirmação e diz o que se perde.
