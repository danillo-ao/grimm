# Design do Grimm

Tela de trabalho, não página de marketing: densa, escura, familiar para quem usa um cliente Git ou o IntelliJ.

## Identidade

- A marca é o ícone de `assets/`: preto, vermelho e creme. A tela usa as três cores em outra proporção: quase tudo tinta, texto em creme, pouco vermelho.
- **Superfície não tem matiz visível.** Os neutros são tinta (croma até 0,002). Um tom vinho em todas as superfícies soma e deixa a tela inteira vermelha.
- **Vermelho é a marca, nunca um estado** (`PRIMARY`). Só aparece como o ícone: forma cheia com creme por cima. Está na ação principal e no quadrado do ícone da seção atual. Em texto, número, linha ou contorno ele leria como erro, então ali não entra.
- **Uma ação principal por lista.** Uma coluna de botões vermelhos vira alarme: em Conflitos, só o próximo arquivo a resolver tem o botão cheio.
- **Âmbar pede atenção** (`ALERT`): conflito, falha e o que apaga. Fica em ícone, número, texto curto e contorno, sempre com a palavra que diz o que é.
- Área grande de conflito usa `ALERT_FILL`, escuro e pouco saturado; quem chama a atenção é o contorno `ALERT`. Botão que apaga é `ALERT_FILL` com contorno: a forma o separa da ação principal, mesmo para quem não distingue as cores.
- **Foco é creme** e a seleção de texto é violeta: nenhum dos dois pode parecer um aviso.
- Azul, verde e cinza são modificação, adição e exclusão, como no IntelliJ. Os preenchimentos têm peso parecido entre si.
- A sintaxe não usa vermelho nem laranja: eles se confundem com a marca e com o conflito.

- **Hash de commit** tem cor própria, escolhida pelo primeiro dígito (`HASH`): oito matizes em dois tons, longe do vermelho e do âmbar. A cor ajuda a achar o mesmo commit em outra lista; não quer dizer estado, e por isso só pinta o texto do hash.
- **Gráfico** tem uma cor por assunto: azul para commits, no tempo e por autor, verde-água para branches, que perde cor conforme a branch envelhece, e violeta para arquivos. O azul de commits é vizinho do de modificação e do violeta: eles nunca dividem um gráfico, e o nome ao lado da barra diz o assunto. O creme sobra para texto e foco. Linhas adicionadas e removidas usam o verde e o cinza do diff. Cor de estado só quando a barra é o próprio estado, como em Alterações por tipo.

- **Linha da árvore** tem uma cor por coluna (`LANES`), só para seguir a linha com os olhos. Vizinhas se distinguem também para quem é daltônico. Commit é ponto cheio e merge é ponto vazado: a forma diz o que é, não a cor.

## Gráficos

- Barras com o valor sempre escrito, sem eixo nem grade: são poucos números e todos cabem.
- Gradiente só dentro do mesmo matiz ou de um vizinho, do fundo para a ponta: o lado claro é onde o valor termina. O painel clareia de leve em cima.
- O nome fica em texto ao lado da barra. A cor nunca é a única pista.
- Adicionadas e removidas saem do mesmo zero, para cima e para baixo, na mesma escala.
- Dia e hora é uma grade: o tom mostra os picos, e a célula só escreve o número sob o ponteiro, sem transição. É a exceção ao valor sempre escrito. Quatro tons (`CHART_HOURS`), do escuro ao claro, cada um com a cor de texto que se lê sobre ele.
- Sem animação de entrada: é dado para ler, e a seção é visitada várias vezes ao dia.

## Projetos

- **Um seletor no topo da lateral**, com o nome do projeto ativo. Por isso o título da página é a seção, e não o projeto outra vez. A lista só existe quando se vai trocar: aberta o tempo todo, ela empurrava as seções e repetia caminhos.
- **A pasta é título de grupo**, escrita uma vez, e o projeto é uma linha com o nome. O caminho perde o começo, porque é o fim que distingue.
- Marca de seleção no ativo, além do fundo. "Pasta não encontrada" é texto neutro: não é conflito nem perigo.
- Sem ícone nem inicial colorida por projeto: o nome é o que se lê, e cor aqui pareceria estado.

## Listas

- A largura vai para o que identifica a linha: nome, assunto ou mensagem. Data, hash e ações ocupam só o que mostram.
- O valor de rotina é `TEXT_SOFT`; o que pede atenção, como uma branch atrás do upstream, é `TEXT`. Sem cor nova.
- Branch e tag de um commit são pills inteiras, e quem cede espaço é o assunto. A de tag tem o ícone de tag.
- **Tags** seguem o GitHub: uma caixa com duas linhas de texto por tag, o nome e a mensagem em cima, o commit e a data embaixo. São poucos dados curtos, e em colunas eles ficavam longe um do outro.
- **Branches** usam a mesma caixa, com o hash e o assunto sob o nome, e colunas só para o que se compara entre linhas. As visões ficam em cima, com a contagem de cada uma; a escolhida tem contorno, além do fundo.
- **Atrás e à frente** saem de um eixo, na mesma escala, como no GitHub: o cabeçalho diz cada lado e o número fica sempre escrito. À frente usa o verde-água de branches, porque é o que ela tem de próprio; atrás é neutro.
- **Conflitos** usam a caixa com um grupo por decisão: resolver no editor ou escolher um lado. O título do grupo é o cabeçalho das colunas, e a ação que se repete, "Aceitar", é escrita nele uma vez: na linha ficam só "Nosso" e "Deles". Sem Resolver, o lugar do botão diz o motivo em `TEXT_SOFT`: é informação, não alerta.
- **O estado de cada lado** em Conflitos é só a palavra na cor do estado, sem fundo, porque é o que se compara antes de aceitar. "Excluído" e "ausente" são âmbar, e não o cinza de exclusão: ali, aceitar o lado apaga o arquivo.
- **Alterações** usam a caixa com um grupo por destino: o que já está no índice, o que só está na pasta e o que o Git não acompanha. A palavra do estado some onde o título já a diz. Pasta nova é uma linha só, com a contagem: centenas de arquivos gerados não escondem os poucos editados. A linha inteira abre o diff, como na árvore. Pôr e tirar do índice são ícones soltos no fim da linha, `+` e `−`, sempre à vista; a ação do grupo é texto no título, sem contorno.
- Em um caminho, a pasta é `TEXT_SOFT` e o arquivo é `TEXT`. Sem espaço, some o começo.
- Ações da mesma linha com texto formam um grupo só, com um contorno. Vários botões soltos repetidos por linha pesam mais que o conteúdo.
- A linha sob o ponteiro clareia, sem transição: só liga o começo ao fim.

## Configurações

- Um painel por assunto, com uma linha por opção: o nome e o efeito à esquerda, o controle à direita. Largura limitada, para o controle ficar perto do texto, e no centro da página.
- Toda opção é uma lista de escolhas, mesmo quando são duas: o valor em uso fica escrito.
- Muda na hora, sem botão de salvar e sem aviso de sucesso.
- Versão nova aparece como texto no item da lateral. Não é perigo nem conflito, então não usa âmbar, e não interrompe.

## Perfil do GitHub

- Fica junto de Configurações, no pé da lateral: é da conta, e não do projeto. Sem conta, o item não existe, em vez de aparecer desligado.
- O calendário usa os tons de Dia e hora (`CHART_HOURS`), e não o verde do GitHub, que aqui quer dizer adição. O quadrado não tem lugar para o número: ele aparece sob o ponteiro, e o total fica escrito em cima.
- Contribuição privada usa a cor de Outros: o GitHub conta, mas não diz o que é.
- Sem animação, como nos outros gráficos.

## Tipografia

IBM Plex Sans na interface, JetBrains Mono em código, caminhos e hashes. Sem ligaduras: em um merge, `=>` precisa aparecer como foi escrito. O egui não desliga ligadura, então as fontes em `apps/desktop/assets/fonts/` vêm sem a tabela `GSUB`.

## Merge

A assinatura do produto são as faixas que ligam cada mudança ao lugar dela no resultado. Na cor cheia do estado: falta decidir. Na mesma cor, atenuada (`SETTLED`): tratada. Os botões ficam nas faixas, com o aceitar do lado do resultado.

- **Barra em duas linhas**: o arquivo em cima, as ferramentas embaixo. À esquerda o que muda o resultado, à direita o que muda a visualização, como no IntelliJ.
- **Trecho tratado** mantém a cor do estado, com preenchimento e contorno na mesma opacidade reduzida: dá para ver o que ele era, e o que falta decidir continua na frente. No lugar dos botões fica o que foi feito com o lado: círculo com tique para aceito, em `TEXT`, e círculo com traço para ignorado, em `TEXT_SOFT`. O círculo é estado; o ícone solto é ação. Nada de verde: ali ele quer dizer adição.
- **Palavra diferente** fica em uma caixa com `ALERT_WORD` ou `MODIFIED_WORD` e contorno da cor do estado, para não depender só do tom do fundo. A caixa é mais baixa que a linha: encostada na borda da faixa, ela sumia. O espaço em volta da palavra fica fora.
- **Trecho recolhido** é uma linha neutra com a contagem. Sem cor de estado: ali não há nada a decidir.
- **Menu e ajustes** abrem sobre a tela, com o clique direito dando as mesmas ações das faixas para uma seleção inteira.

## Árvore e diff

- **Linha inteira clicável** na árvore, porque abrir o commit é a única ação ali. O nome da branch vem antes do assunto: é por ele que se acha o lugar.
- **Diff em uma coluna**, com os números das duas versões e os sinais `+` e `−` do Git, que valem sem a cor. Fundo verde e cinza, como no merge; vermelho não é exclusão.
- **Distância** se diz por extenso, "2 à frente e 1 atrás". Seta e cor obrigariam a decorar o lado. Só a lista de branches tem barras, porque lá um cabeçalho dá nome aos lados.

## Movimento

| Onde | O quê | Por quê |
|---|---|---|
| Botões | o fundo muda no mesmo quadro, sem transição | resposta ao clique |
| Diálogo | entrada por opacidade, 200 ms, desaceleração forte | é raro e interrompe |

Não animar: troca de seção ou de projeto, o seletor de projetos, linhas da árvore, `F7`, aceitar e ignorar, faixas, rolagem, menus e trechos recolhidos. São ações repetidas o dia todo, muitas pelo teclado. Nada muda de tamanho nem de lugar.

## Regras

- Token para toda cor, fonte e espaçamento (`apps/desktop/src/tokens.rs`).
- Toda lista tem os estados carregando, vazio, erro e cheio.
- Ação de linha de uso comum fica à vista; as raras e as que apagam ficam em "Mais ações".
- Ação que apaga ou descarta pede confirmação e diz o que se perde.
