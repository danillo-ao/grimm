# SPEC-0007: Ferramentas do editor de merge

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Merge |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0003, SPEC-0004 |
| Altera | SPEC-0003 (destaque de palavras e conflitos simples deixam de estar fora de escopo), SPEC-0004 (barra, ajustes e ações por mudança) |

## Objetivo

Dar ao editor de merge do desktop as funcionalidades da barra de merge do IntelliJ.

## Fora de escopo

O que o IntelliJ faz com o índice da IDE ou com IA: resolver conflitos em imports, inspeções, breadcrumbs e "Resolve with AI". Também a marcação lateral de linhas alteradas com reversão, coberta por comparar a base com o resultado.

## Domínio

- `Whitespace`: como os espaços contam ao comparar linhas. `Keep` compara tudo, `Trim` ignora os das pontas, `Ignore` ignora todos.
- **Início** (`start`): de onde o resultado parte. É a base mais as mudanças que são só de espaço e a política escondeu. Se os dois lados mudaram só espaços na mesma linha, vale o nosso. Com `Keep`, é a própria base.
- **Conflito simples**: conflito em que os dois lados mudaram palavras diferentes, com ao menos uma palavra inalterada entre elas. `Chunk::resolution` traz as linhas já combinadas.

## Barra

| Ferramenta | Efeito |
|---|---|
| Mudança anterior e próxima | Como na SPEC-0004 |
| Comparar | Abre lado a lado: cada lado ou a base com o resultado, os dois lados entre si, a base com cada lado |
| Aplicar sem conflito | Como na SPEC-0004; depois mostra a primeira pendência |
| Resolver conflitos simples | Aplica o que não conflita e combina os conflitos simples |
| Reabrir mudanças | Devolve à base e ao estado pendente tudo o que já foi decidido |
| Espaços | Considerar, ignorar nas pontas ou ignorar todos. Refaz a comparação do zero |
| Destaque | Linhas, ou linhas e palavras |
| Recolher trechos iguais | Esconde linhas sem mudança nos três painéis; um clique mostra o trecho |
| Rolagem sincronizada | Liga e desliga |
| Ajustes | Aplicar sem conflito ao abrir, quebra de linha, espaços visíveis, guias de recuo, números de linha e linhas de contexto ao recolher |
| Ajuda | Atalhos e gestos |

Cada lado tem **Detalhes**: os commits daquele lado que mudaram o arquivo. Em rebase, cherry-pick e revert, o lado deles é o commit em curso.

## Ações por mudança

- Nas faixas: aceitar, ignorar e, no conflito simples, resolver.
- Com Ctrl ou Cmd, aceitar fica só com aquele lado e ignorar vale para os dois.
- No menu de contexto, sobre uma mudança ou uma seleção: aceitar, ficar só com um lado, ignorar, resolver e reabrir.

## Regras

- Um conflito só se resolve sozinho por pedido, e enquanto nenhum lado foi tratado nem o trecho foi editado à mão.
- Trocar a política de espaços com edições pede confirmação.
- Toda ação que muda o resultado se desfaz com um passo de desfazer.
- Os ajustes ficam guardados neste computador e valem para todos os projetos.

## Critérios de aceite

- **CA-01**: ignorando espaços, uma linha que só mudou de espaço não vira chunk, e a mudança fica no início do resultado.
- **CA-02**: conflito em palavras separadas traz a resolução com as duas mudanças; na mesma palavra, em palavras vizinhas ou com inserções diferentes no mesmo lugar, não traz.
- **CA-03**: resolver conflitos simples aplica também o que não conflita, não toca nos demais conflitos nem em trecho editado à mão.
- **CA-04**: ficar só com um lado resolve o conflito sem o texto do outro.
- **CA-05**: reabrir devolve o texto e o estado pendente da mudança, sem mexer nas outras.
- **CA-06**: o destaque marca só as palavras diferentes e respeita a política de espaços.
- **CA-07**: recolher esconde as mesmas linhas nos três painéis; trecho em que o resultado ganhou ou perdeu linhas fica aberto.
- **CA-08**: os detalhes listam só os commits de cada lado que mudaram o arquivo; no rebase, só o commit em curso do lado deles.
- **CA-09**: ajustes ausentes ou corrompidos voltam ao padrão.
- **CA-10** (*verificação manual*): faixas, botões e rolagem acompanham os trechos com linhas recolhidas e com quebra de linha.
- **CA-11** (*verificação manual*): comparar mostra o resultado como está no momento.
