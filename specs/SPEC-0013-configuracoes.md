# SPEC-0013: Configurações

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Settings, Updates e GitHub |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0001, SPEC-0002, SPEC-0005, SPEC-0008 |
| Altera | SPEC-0002 (o limite de commits passa a ser configurável), SPEC-0005 e SPEC-0008 (atualização deixa de estar fora de escopo), SPEC-0009 (a seção que abre com o projeto é escolhida) |

## Objetivo

A pessoa decide como o Grimm se comporta, sabe quando há versão nova e conecta a conta do GitHub, em um lugar só.

## Fora de escopo

Instalar a atualização sem a pessoa, atualizar a CLI sozinha, instalar a CLI pelo desktop, GitHub Enterprise, mais de uma conta e qualquer função que use a conta conectada. Os ajustes do editor de merge continuam na barra dele (SPEC-0007).

## Onde fica

No desktop, Configurações é o último item da lateral e abre mesmo sem projeto ativo. O que muda vale na hora, sem botão de salvar.

As escolhas ficam em `settings.json`, na mesma pasta do `workspace.json`, e são as mesmas para a CLI e o desktop. A escrita é atômica.

## Opções

| Grupo | Opção | Valores | Padrão |
|---|---|---|---|
| Aplicativo | Ao abrir um projeto | Alterações, Resumo, Commits | Alterações |
| Aplicativo | Ao voltar para a janela | Recarregar, Não recarregar | Recarregar |
| Aplicativo | Commits na lista | 100, 200, 500, 1000 | 200 |
| Atualizações | Atualizações automáticas | Baixar e avisar, Só avisar, Só quando eu buscar | Só avisar |
| Linha de comando | Commits em `grimm commits` | 20, 50, 100, 200 | 50 |
| Linha de comando | Espaços em `grimm resolve` | Considerar, Ignorar nas pontas, Ignorar todos | Considerar |

- Um projeto com conflitos continua abrindo em Conflitos.
- Na CLI, `grimm config` mostra as opções da linha de comando, e `--commits <n>` e `--whitespace <keep|trim|ignore>` as mudam. `grimm commits -n` vale sobre a configuração.

## Atualizações

- A versão mais recente é a da última release de `danillo-ao/grimm-releases` (`GRIMM_RELEASES_URL` sobrepõe).
- Fora do modo Só quando eu buscar, o desktop busca ao abrir e, enquanto aberto, uma vez por dia. Havendo versão nova, o item Configurações diz qual.
- Baixar traz o instalador deste sistema para a pasta de cache. Instalar é sempre um clique da pessoa, em Abrir instalador.
- Falha em uma busca aparece só em Configurações, e nunca interrompe.
- `grimm update` diz se há versão nova e onde baixá-la.
- Os instaladores não são assinados (SPEC-0005): a garantia de origem é o HTTPS do GitHub, e só ele é aceito.

## GitHub

- Quem conecta é o GitHub CLI (`gh`), que guarda a credencial no cofre do sistema ([ADR 0005](../docs/adr/0005-gh-e-curl.md)). O Grimm nunca lê o token nem a senha.
- Conectar mostra um código, que a pessoa digita na página do GitHub. Dá para cancelar enquanto espera.
- A conexão é a mesma do comando `gh`: Desconectar também tira a conta dele, e por isso pede confirmação.
- Na CLI, use o próprio `gh auth login`.

## Critérios de aceite

- **CA-01**: uma opção mudada continua valendo depois de reabrir, para a CLI e o desktop; sem arquivo ou sem o campo, vale o padrão.
- **CA-02**: um `settings.json` corrompido gera erro, nunca é sobrescrito e não dispara busca automática.
- **CA-03**: só uma versão maior é novidade (0.10.0 é maior que 0.9.0); sem release publicada, o Grimm diz isso.
- **CA-04**: ao abrir, Baixar e avisar deixa o instalador pronto, Só avisar não baixa, e Só quando eu buscar não acessa a rede.
- **CA-05**: uma busca que falha não mostra aviso fora de Configurações.
- **CA-06**: o projeto abre na seção escolhida, e em Conflitos se houver conflito.
- **CA-07**: voltar para a janela só recarrega se a opção pedir, e a lista de commits respeita o limite.
- **CA-08**: `grimm config` muda o que `grimm commits` e `grimm resolve` fazem; `-n` vale sobre a configuração.
- **CA-09**: conectar mostra o código e, depois de autorizado, a conta; cancelar encerra o pedido.
- **CA-10**: desconectar só acontece depois da confirmação.
- **CA-11**: Configurações abre sem projeto ativo.
- **CA-12** (*verificação manual*): autorizar uma conta de verdade, e baixar e abrir o instalador em cada sistema.
