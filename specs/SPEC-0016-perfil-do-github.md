# SPEC-0016: Perfil do GitHub

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | GitHub (desktop) |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0013 |
| Altera | SPEC-0013 (a conta conectada passa a ter um uso) |

## Objetivo

Quem conectou a conta vê no Grimm o resumo que o GitHub mostra no perfil, sem abrir o navegador.

## Fora de escopo

Perfil de outras pessoas, escolher o ano, a linha do tempo mês a mês, foto, conquistas (o GitHub não as oferece na API), editar o perfil e comando na CLI.

## Onde fica

Item Perfil do GitHub na lateral, logo acima de Configurações. É da conta, e não do projeto: abre mesmo sem projeto ativo.

- Só existe com uma conta conectada. Aparece e some assim que a conta conecta ou desconecta em Configurações, e, se isso foi feito pelo `gh`, ao voltar para a janela.
- Saber se há conta não acessa a rede. O perfil só é lido quando a seção é aberta, a cada abertura e em Recarregar.

## O que mostra

| Parte | Conteúdo |
|---|---|
| Pessoa | Nome, login, ano de entrada, bio, empresa, local, site e organizações; seguidores, quem segue, repositórios e favoritos |
| Contribuições no último ano | O total e o calendário, com um quadrado por dia nos mesmos cinco níveis do GitHub |
| Contribuições por tipo | Commits, pull requests, revisões, issues, repositórios criados e as privadas que o GitHub só conta. Somam o total |
| Commits por repositório | Os 10 repositórios com mais commits da pessoa no período |
| Repositórios em destaque | Os fixados no perfil ou, sem eles, os mais populares, como o GitHub escolhe. Cada um abre no navegador |

- O período é o do GitHub: os últimos 12 meses.
- Campo que a pessoa não preencheu não aparece.
- O GitHub pode negar parte da resposta, como repositórios de uma organização que exige outro login. O resto continua aparecendo.

## Critérios de aceite

- **CA-01**: o item só aparece com a conta conectada, acompanha a conexão e abre sem projeto ativo.
- **CA-02**: o Grimm não consulta o perfil antes de a seção ser aberta.
- **CA-03**: os números por tipo, com as privadas, somam o total do calendário.
- **CA-04**: cada dia fica na linha do seu dia da semana e diz a data e quantas contribuições teve.
- **CA-05**: uma falha aparece na seção, com o motivo, e Recarregar tenta de novo.
- **CA-06**: um perfil sem contribuições nem repositórios diz isso, sem erro; o que o GitHub negou fica de fora.
- **CA-07** (*verificação manual*): os números são os mesmos da página do perfil de uma conta de verdade.
