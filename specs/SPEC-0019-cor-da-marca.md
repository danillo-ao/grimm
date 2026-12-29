# SPEC-0019: Cor da marca e cor de atenção

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Desktop |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0004, SPEC-0008, SPEC-0009, SPEC-0011, SPEC-0014 |
| Altera | SPEC-0004 (a cor do conflito), SPEC-0009 (as cores de hash), SPEC-0011 (o topo da página), SPEC-0014 (os tons de Dia e hora) |

## Objetivo

O app tem a cor do ícone, o vermelho, sem que ela pareça dizer que algo deu errado.

## Fora de escopo

Tema claro, escolha de cores pela pessoa, cor na CLI e mudança no ícone.

## Regras

### Vermelho é a marca

- Aparece só como forma cheia com desenho ou texto creme por cima, como no ícone: a ação principal e a seção em que a pessoa está.
- Nunca é texto, número, linha, contorno nem barra de gráfico, e nunca diz estado.
- Há no máximo uma ação principal à vista por lista. Em Conflitos, é o Resolver do primeiro arquivo que abre no editor.

### Âmbar é atenção

- Conflito, falha e ação que apaga ou descarta usam âmbar, sempre com o texto que diz o que é.
- A ação que apaga tem fundo escuro e contorno âmbar. Ela difere da principal pela forma, não só pela cor.

### As outras cores

- Hash, linha da árvore, gráfico, sintaxe e seleção de texto ficam longe do vermelho e do âmbar.
- Commits, nos gráficos, usam azul, e não o creme do texto.
- O foco do teclado é creme.

### Topo da página

- O título é a seção, como em Configurações. O projeto está no seletor, sempre à vista.
- Embaixo continuam a branch atual, a distância e a última busca.

### Conflitos

- Aceitar nosso e Aceitar deles formam um grupo só, como as ações de um stash.

## Critérios de aceite

- **CA-01**: o texto tem contraste de pelo menos 4,5 sobre a cor da marca, e o âmbar, sobre todas as superfícies. O código, inclusive comentário, tem pelo menos 4,5 sobre um conflito.
- **CA-02**: nenhuma cor de hash, árvore, gráfico, sintaxe ou estado tem o matiz da marca, e só o que pede atenção tem o do âmbar.
- **CA-03**: o título da página é a seção, e o seletor diz o projeto.
- **CA-04** (*verificação manual*): em Conflitos com vários arquivos, só o primeiro Resolver é vermelho.
- **CA-05** (*verificação manual*): na confirmação de excluir, o botão que apaga não se confunde com a ação principal.
