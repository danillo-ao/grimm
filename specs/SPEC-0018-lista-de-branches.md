# SPEC-0018: Lista de branches

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Repository (desktop) |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0002, SPEC-0009, SPEC-0011, SPEC-0014, SPEC-0017 |
| Altera | SPEC-0011 (como Branches mostra a distância até a padrão e o que some em janela estreita), SPEC-0014 (as colunas e a data de Branches) |

## Objetivo

Achar, como na página de branches do GitHub, em quais branches se trabalha, quais ficaram para trás e o que cada uma tem que a padrão não tem.

## Fora de escopo

Criar, trocar, renomear ou excluir branch; pull requests, checks e a visão "Yours" do GitHub; autor do último commit; escolher a ordem; e mudar a CLI.

## Regras

### Visões

| Visão | O que traz | Ordem |
|---|---|---|
| Todas | Locais e remotas, a que abre primeiro | A atual, as outras locais e as remotas, da mais recente para a mais antiga |
| Ativas | Locais com commit nos últimos 90 dias | Da mais recente para a mais antiga |
| Antigas | Locais sem commit nos últimos 90 dias | Da mais antiga para a mais recente |
| Remotas | As remotas | Da mais recente para a mais antiga |

- A branch padrão não entra em Ativas nem em Antigas. A local de mesmo nome que a de `origin` também é a padrão.
- Cada visão diz quantas branches tem. Com texto na busca, o número é o das encontradas, e mostra em que visão elas estão.
- A visão escolhida continua ao trocar de seção ou de projeto, até o app fechar.

### Linha

- As branches ficam em uma caixa com contorno, como as tags. Em cima, o nome e as marcas "atual", "padrão" e "remota". Embaixo, o hash e o assunto do último commit.
- **Atualizada** diz há quanto tempo foi o último commit. A data inteira aparece ao passar o ponteiro.
- **Atrás e À frente** são os commits até a branch padrão, dos dois lados de um eixo, com o número sempre escrito e uma barra. Todas as barras têm a mesma escala, que não muda com a visão nem com a busca.
- Sem nenhum commit à frente, o lado direito diz "integrada". A padrão igual a si mesma fica sem distância.
- O leitor de tela lê a distância por extenso, como antes.
- Em janela estreita, quem some é Atualizada.
- O que já existia continua: Acompanha, buscar por nome, assunto e hash, selecionar e copiar os textos, a cor do hash e o botão que compara.

## Critérios de aceite

- **CA-01**: cada visão traz só as suas branches, na ordem da tabela, e a padrão não entra em Ativas nem em Antigas.
- **CA-02**: com texto na busca, o número de cada visão é o das branches encontradas, e uma visão sem nenhuma diz isso.
- **CA-03**: o hash e o assunto ficam sob o nome, e nada se sobrepõe nem sai da caixa na menor janela.
- **CA-04**: as barras têm a mesma escala, atrás para a esquerda e à frente para a direita, e um commit já aparece.
- **CA-05**: o tempo desde o último commit sai em minutos, horas, dias, meses ou anos, no singular e no plural.
