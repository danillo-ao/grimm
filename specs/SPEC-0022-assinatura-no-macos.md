# SPEC-0022: Assinatura e notarização no macOS

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Distribuição |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0005, SPEC-0020 |
| Altera | SPEC-0005 (assinatura e notarização no macOS deixam de estar fora de escopo), SPEC-0013 (o instalador do macOS passa a ser assinado) |

## Objetivo

Quem baixa o Grimm no macOS abre o app sem contornar o bloqueio do sistema.

## Fora de escopo

Assinar os instaladores do Windows e do Linux, e a Mac App Store.

## Regras

- A assinatura usa duas variáveis de ambiente. Nenhuma credencial fica no repositório.

| Variável | Valor |
|---|---|
| `GRIMM_SIGN_IDENTITY` | nome do certificado Developer ID Application no Keychain |
| `GRIMM_NOTARY_PROFILE` | perfil salvo com `xcrun notarytool store-credentials` |

- Com as duas, `make build` assina e notariza o app e o `.dmg`, e anexa a eles o comprovante da Apple, que vale sem internet.
- Sem nenhuma, `make build` faz a assinatura local (ad hoc), que serve só para a própria máquina.
- Com apenas uma, `make build` para antes de compilar e diz qual falta.
- `make release` no macOS exige as duas.
- A CLI avulsa do macOS é a mesma que vai dentro do app, assinada e notarizada com ele.

## Critérios de aceite (*verificação manual*)

- **CA-01**: com as duas variáveis, o `spctl` aceita o app e o `.dmg` como `Notarized Developer ID`, e o `stapler validate` aceita os dois.
- **CA-02**: a CLI do `.tar.gz` tem a assinatura do certificado e roda.
- **CA-03**: sem as variáveis, `make build` termina e `make release` recusa.
- **CA-04**: com só uma das variáveis, `make build` recusa e diz qual falta.
