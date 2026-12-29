# SPEC-0014: Leitura das listas

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Repository (desktop) |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0008, SPEC-0009, SPEC-0010, SPEC-0011, SPEC-0012, SPEC-0013 |
| Altera | SPEC-0011 (o que Branches escreve em Acompanha), SPEC-0012 (os tons e o número de Dia e hora) |

## Objetivo

Ler uma linha inteira sem texto cortado onde há espaço sobrando, e achar de relance o que foge da rotina.

## Fora de escopo

Escolher, ordenar ou redimensionar colunas, e mudar a CLI.

## Regras

### Colunas

- Data, hash e ações têm a largura do que mostram. Autor, Acompanha e Até a padrão têm um limite. O espaço que sobra vai para nome, assunto e mensagem.
- Data deste ano sai com a hora e sem o ano: "29/12, 10:05". Na de outro ano, o ano toma o lugar da hora: "18/12/2025". Os detalhes de um commit continuam com a data inteira.
- A linha sob o ponteiro clareia, para ligar o começo ao fim dela.

### Referências de um commit

- Cada branch ou tag que aponta para o commit é uma pill inteira, em Commits e na Árvore. Quem cede espaço é o assunto.
- A pill de uma tag tem o ícone de tag, que o leitor de tela lê como "Tag".
- As que não cabem viram "+n", com os nomes ao passar o ponteiro.

### Branches

- Acompanha diz primeiro a distância e depois de quem: "2 à frente de origin". Só escreve o nome do upstream inteiro se ele for diferente do nome da branch.
- O que foge da rotina fica mais claro: branch à frente ou atrás do upstream, upstream removido e branch com commits fora da padrão.

### Stashes

- As ações de um stash formam um grupo só: Aplicar, Aplicar e remover, e Mais ações.

### Dia e hora

- Quatro tons, do escuro ao claro: o pico é a célula mais clara. O número só aparece na célula sob o ponteiro, e é legível em todos os tons. O leitor de tela lê todos.

### Configurações

- Os painéis ficam no centro da página.

## Critérios de aceite

- **CA-01**: as colunas somam a largura da página, nenhuma passa do limite, e data, hash e ações não encolhem.
- **CA-02**: a data deste ano sai com a hora e sem o ano, e a de outro ano, com o ano e sem a hora.
- **CA-03**: só a pill de tag tem o ícone, em Commits e na Árvore.
- **CA-04**: Acompanha abrevia o upstream de mesmo nome e escreve inteiro o de nome diferente.
- **CA-05**: em Configurações, a sobra dos dois lados é a mesma.
- **CA-06**: o número de Dia e hora tem contraste de pelo menos 4,5 em todos os tons.
- **CA-07**: a célula de Dia e hora só escreve o número sob o ponteiro.
