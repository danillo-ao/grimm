# SPEC-0023: Lista de conflitos

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Merge (desktop) |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0003, SPEC-0014, SPEC-0018, SPEC-0019 |
| Altera | SPEC-0003 (a lista já diz se o editor abre o arquivo), SPEC-0014 (Conflitos deixa de ser uma tabela sem contorno) |

## Objetivo

Ver de relance o que cada arquivo em conflito pede: abrir o editor ou só escolher um lado. E achar o que foge da rotina, como um arquivo que um dos lados excluiu.

## Fora de escopo

Aceitar um lado para vários arquivos de uma vez, buscar na lista, contar os trechos de cada arquivo, e mudar a CLI.

## Regras

- Os arquivos ficam em uma caixa com contorno, em dois grupos: **Resolver no editor**, com os que o editor pode abrir, e **Escolher um lado**, com os outros. Cada grupo mantém a ordem do Git. Grupo sem arquivo não aparece.
- O editor abre o arquivo que os dois lados têm, como arquivo comum e em UTF-8. Binário, texto em outra codificação, link simbólico, submódulo e arquivo que um lado excluiu ficam em Escolher um lado. É a mesma regra que vale ao abrir.
- No lugar do Resolver, a linha diz por que o editor não abre o arquivo: "binário", "não é UTF-8", "link simbólico" ou "submódulo". Ao passar o ponteiro, aparece a explicação e, no texto em outra codificação, como juntar os lados fora do app. No arquivo que um lado excluiu, a coluna do lado já diz.
- O título do grupo é também o cabeçalho das colunas: diz quantos arquivos tem e dá nome aos lados, "Nosso: main" e "Deles: feature".
- O caminho tem a pasta em segundo plano e o nome do arquivo em destaque. Quando não cabe, perde o começo, e aparece inteiro ao passar o ponteiro.
- O que cada lado fez com o arquivo é uma palavra na cor do estado, sem fundo: "modificado" em azul e "adicionado" em verde. "Excluído" e "ausente" são âmbar, porque aceitar esse lado exclui o arquivo. Sem cor nova.
- **Aceitar** está escrito uma vez, no cabeçalho, sobre os botões "Nosso" e "Deles". Ao passar o ponteiro, o botão diz o nome do lado. O leitor de tela lê "Aceitar nosso" e "Aceitar deles".
- As ações ficam no mesmo lugar em todas as linhas, inclusive nas que não têm Resolver.
- O que já existia continua: a confirmação antes de aceitar um lado, um só Resolver em destaque (SPEC-0019), selecionar e copiar os textos, e a linha que clareia sob o ponteiro.

## Critérios de aceite

- **CA-01**: cada arquivo aparece no grupo do que ele pede, na ordem do Git, e um grupo vazio não aparece.
- **CA-02**: na menor janela, com um caminho e uma branch longos, nada se sobrepõe nem sai da caixa, e o nome do arquivo aparece inteiro.
- **CA-03**: "Nosso" e "Deles" ficam na mesma coluna com e sem Resolver, e pedem confirmação para o lado certo.
- **CA-04**: binário e texto fora de UTF-8, em qualquer uma das versões, não são oferecidos ao editor, e um arquivo de texto do mesmo merge continua sendo. O texto em outra codificação, resolvido fora do app, é aceito como está no disco.
- **CA-05**: cada motivo sai certo, inclusive link simbólico e submódulo, e aparece inteiro no lugar do Resolver, também na menor janela. Arquivo excluído não repete o motivo.
- **CA-06**: "modificado" e "excluído" aparecem escritos em cores diferentes.
