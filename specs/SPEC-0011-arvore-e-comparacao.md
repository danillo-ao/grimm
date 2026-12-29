# SPEC-0011: Árvore de commits, detalhes e comparação de branches

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Repository |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0002, SPEC-0008, SPEC-0009 |
| Altera | SPEC-0002 (Branches ganha a distância até a branch padrão, e o diff de um commit deixa de estar fora de escopo), SPEC-0009 (o grafo de commits deixa de estar fora de escopo) |

## Objetivo

Ver como as branches nasceram e se juntaram, o que cada commit mudou e quanto cada branch está à frente ou atrás do remote e da branch padrão, como no GitHub. A única escrita é a busca, que só atualiza o que se sabe dos remotes.

## Fora de escopo

- `git pull` e `git push`, busca automática e busca de um remote só.
- O que só existe no GitHub: pull requests, issues, Actions, estrelas e forks.
- Navegar pelos arquivos de um commit, blame e histórico de um arquivo.
- Escolher na tela duas branches quaisquer para comparar; na CLI, dá.

## Casos de uso

| Ação | CLI | Desktop |
|---|---|---|
| Ver a árvore | `grimm tree [-n 50]` | Seção Árvore, com os 1000 commits mais recentes |
| Ver um commit | `grimm show <commit>` | Clicar na linha da Árvore, ou o botão da linha em Commits e Tags |
| Ver as distâncias | `grimm branches`, `grimm status` | Seção Branches e o topo de toda seção |
| Buscar dos remotes | `grimm fetch` | Botão no topo de toda seção de projeto |
| Comparar | `grimm compare <branch> [base]` | Botão da linha em Branches |

## Regras

### Árvore

- Reúne os commits do HEAD, das branches locais e remotas e das tags. Stash não entra.
- Um commit nunca aparece antes de um filho dele. Entre os que podem vir, o mais recente vem primeiro.
- O primeiro pai continua na coluna do filho. Os outros pais de um merge entram na coluna que já leva até eles ou, se não houver, na primeira livre.
- A cor da linha só ajuda a seguir a coluna. O merge se reconhece pelo desenho, e o leitor de tela diz que é um.
- Com texto na busca, ficam só os commits encontrados, sem as linhas, que ligariam commits que não estão na tela.

### Detalhes de um commit

- Autor, e-mail, data, hash completo, pais, mensagem inteira, arquivos com linhas adicionadas e removidas, e o diff.
- Um merge é comparado com o primeiro pai, e o primeiro commit com a pasta vazia.
- Arquivo binário diz que é binário, sem contagem.
- O desktop mostra as primeiras 20 000 linhas do diff e avisa quando há mais. A CLI não mostra o diff.

### Distância

- **Até o upstream**: commits que só a branch tem (à frente) e que só o upstream tem (atrás). Igual é "em dia"; sem upstream, a lista diz isso.
- **Até a branch padrão**: a mesma conta. À frente zero quer dizer que tudo dela já está na padrão: "integrada".
- A branch padrão é a que `origin/HEAD` indica. Sem ele, a primeira que existir entre `origin/main`, `origin/master`, `main` e `master`. Sem nenhuma, a coluna fica vazia.
- Em janela estreita, Branches esconde o assunto do último commit para caber as distâncias.
- O topo da página mostra a distância da branch atual até o upstream e a data da última busca.

### Busca

- Roda `git fetch` em todos os remotes, com a configuração e as credenciais do Git. Não altera branches locais, arquivos nem stashes, e só apaga branches remotas se o Git estiver configurado para isso (`fetch.prune`).
- Sem remotes, a CLI falha com uma mensagem e o desktop não mostra o botão.
- No desktop, o topo diz que a busca está em andamento e o resto do app continua funcionando. O resultado de um projeto que deixou de ser o ativo é ignorado.
- O Git não pede usuário nem senha pelo Grimm: sem credencial guardada, a busca falha com a mensagem dele, sem credenciais de URL.
- Uma busca que falha mantém a data da última busca.

### Comparação

- Mostra os commits que só um dos lados tem, até 200 de cada, e o diff do que a branch mudou desde o ancestral comum, como em um pull request.
- Sem `base`, a CLI usa a branch padrão. O desktop oferece o upstream e a branch padrão.
- Sem ancestral comum, a comparação falha com uma mensagem.

## Critérios de aceite

- **CA-01**: a árvore traz os commits de todas as branches, e nenhum aparece antes de um filho.
- **CA-02**: em um merge, a linha do segundo pai sai do merge e chega ao commit de onde a branch nasceu.
- **CA-03**: os detalhes trazem mensagem, pais, arquivos com nome estranho, renomeados e binários, e a contagem de linhas.
- **CA-04**: os detalhes de um merge mostram o que ele trouxe para o primeiro pai, e os do primeiro commit, todos os arquivos.
- **CA-05**: cada branch informa a distância até a branch padrão.
- **CA-06**: a comparação separa os commits de cada lado e só mostra no diff o que a branch mudou.
- **CA-07**: uma revisão que não existe, ou que parece uma opção do Git, falha com uma mensagem.
- **CA-08**: um repositório sem commits mostra a árvore vazia, sem erro.
- **CA-09**: no desktop, clicar em um commit da árvore mostra os arquivos e o diff dele.
- **CA-10**: no desktop, o topo da página diz a distância da branch atual até o upstream.
- **CA-11**: a busca atualiza as distâncias e a data da última busca, sem mudar a branch local nem os arquivos.
- **CA-12**: uma busca que falha dá uma mensagem sem credenciais e mantém a data anterior; sem remotes, a mensagem diz isso.
- **CA-13**: no desktop, o botão busca dos remotes e o topo passa a mostrar a nova distância.
