# SPEC-0021: Releases no repositório do código

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Distribuição e Updates |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0005, SPEC-0013 |
| Altera | SPEC-0005 (onde ficam os artefatos), SPEC-0013 (onde o app busca versões novas) |

## Objetivo

Código, tag e instaladores de uma versão ficam no mesmo lugar, `danillo-ao/grimm`.

## Fora de escopo

Mudar o que cada release contém ou como é gerada.

## Regras

- `make release` publica em `danillo-ao/grimm` (`RELEASE_REPO` continua sobrepondo).
- O app e a CLI buscam a versão mais recente nas releases de `danillo-ao/grimm` (`GRIMM_RELEASES_URL` continua sobrepondo).
- A busca não usa a conta do GitHub: ela só encontra as releases com o repositório público.

## Critérios de aceite

- **CA-01**: o repositório em que `make release` publica é o mesmo em que o app busca versões novas.
- **CA-02** (*verificação manual*): com o repositório público e uma release publicada, `grimm update` diz se há versão nova.
