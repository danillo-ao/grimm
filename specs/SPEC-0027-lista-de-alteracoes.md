# SPEC-0027: Lista de alterações

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Repository |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0002, SPEC-0011, SPEC-0014, SPEC-0023 |
| Altera | SPEC-0002 (como o desktop mostra as alterações, e o diff de cada uma), SPEC-0014 (Alterações deixa de ser uma tabela sem contorno) |

## Objetivo

Ver de relance o que entra no próximo commit, o que ainda não entra e o que é novo, e ler o que mudou em cada arquivo sem sair do app. Uma pasta nova com centenas de arquivos não pode esconder o resto.

## Fora de escopo

Pôr no índice, tirar do índice, descartar e fazer commit; contar as linhas na lista; editar pelo diff; e mudar a CLI.

## Regras

### Grupos

- Os arquivos ficam em uma caixa com contorno, em grupos, nesta ordem: **Em conflito**, **No índice**, **Na pasta** e **Não rastreados**. Cada título diz quantos arquivos tem. Grupo sem arquivo não aparece.
- Arquivo com uma parte no índice e outra na pasta aparece nos dois grupos, como no `git status`. A contagem da lateral continua sendo a de arquivos.
- A palavra do estado, como "modificado" ou "excluído", só aparece em No índice e Na pasta. Nos outros, o título já diz.
- O caminho tem a pasta em segundo plano e o nome do arquivo em destaque. Quando não cabe, perde o começo, e aparece inteiro ao passar o ponteiro. Arquivo renomeado diz o caminho de antes.

### Pasta nova

- Uma pasta em que o Git não acompanha nada, com dois arquivos ou mais, é uma linha só, com a contagem. Começa recolhida, e clicar mostra ou esconde os arquivos.
- A pasta aberta continua aberta ao trocar de seção, até o app fechar.
- Com texto na busca, cada arquivo encontrado aparece com o caminho inteiro, fora da pasta.

### Diff

- A linha inteira abre o diff do arquivo, na mesma janela dos detalhes de um commit, com o caminho, que dá para copiar.
- Em No índice, o diff é do último commit até o índice. Em Na pasta, do índice até a pasta. O do não rastreado é o arquivo inteiro, como adição.
- A linha de um arquivo em conflito leva a Conflitos.
- Outro repositório dentro da pasta aparece como "repositório" e não abre: o Git não lê os arquivos dele.

## Critérios de aceite

- **CA-01**: cada arquivo aparece no grupo certo, na ordem do Git, o que tem duas partes aparece nos dois, e um grupo vazio não aparece.
- **CA-02**: só a pasta sem nada rastreado é recolhida, e o arquivo novo em uma pasta conhecida fica à vista.
- **CA-03**: clicar na pasta mostra e esconde os arquivos, e a busca acha um arquivo de uma pasta recolhida.
- **CA-04**: o diff do índice e o da pasta do mesmo arquivo trazem só a sua parte, inclusive antes do primeiro commit.
- **CA-05**: o diff vale para renomeado, excluído, binário, vazio e não rastreado, inclusive com nome estranho, e o de um arquivo que não existe mais falha com uma mensagem.
- **CA-06**: no desktop, clicar em um arquivo mostra o diff da parte escolhida, e clicar em um em conflito leva a Conflitos.
- **CA-07**: na menor janela, com um caminho longo, nada se sobrepõe nem sai da caixa, e o nome do arquivo aparece inteiro.
