# Glossário

| Termo | No código | Definição |
|---|---|---|
| Projeto | `Project` | Repositório Git aberto no Grimm, identificado pela raiz |
| Projeto ativo | `Workspace::active` | O único projeto em que o Grimm atua |
| Operação | `Operation` | Merge, rebase, cherry-pick ou revert interrompido |
| Nosso lado | `Side::Ours` | Estágio 2 do índice; painel esquerdo |
| Lado deles | `Side::Theirs` | Estágio 3 do índice; painel direito |
| Base | `base` | Ancestral comum, estágio 1; ponto de partida do resultado |
| Chunk | `Chunk` | Trecho contíguo em que ao menos um lado difere da base |
| Revisão | `revision` | Impressão digital do conflito lido; impede gravar sobre algo que mudou |
| Início | `start` | De onde o resultado parte: a base mais as mudanças só de espaço que a política escondeu |
| Conflito simples | `Chunk::resolution` | Conflito em que os lados mudaram palavras diferentes e podem ser combinados |
| Resumo | `Summary` | Os números do projeto ativo que o desktop mostra em gráficos |
| Semana | `Summary::weeks` | Janela de sete dias; a última termina no fim do dia de hoje |
| Configurações | `settings::Settings` | O que a pessoa escolheu para a CLI e o desktop |
| Comando | `cli::Installation` | O programa `grimm` que o terminal encontra; o app o instala a partir da CLI que traz consigo |
| Ajustes do merge | `merge::Settings` | Como o editor de merge mostra e compara; ficam só no desktop |
| Conta | `Account` | A conta do GitHub conectada no `gh` |
| Perfil | `Profile` | O que o GitHub resume de uma conta: a pessoa, as contribuições e os repositórios em destaque |
| Contribuição | `Contributions` | O que o GitHub conta no calendário de uma conta: commits, pull requests, revisões, issues e repositórios criados |
| Contribuição privada | `Contributions::private` | A que o GitHub conta sem dizer o que foi |
| Árvore | `graph`, `GraphRow` | Os commits de todas as branches e tags, com as linhas que ligam filhos a pais |
| Coluna | `GraphRow::lane` | Onde a linha de um commit é desenhada na árvore |
| Upstream | `Upstream` | A branch remota que uma branch local acompanha |
| Branch padrão | `default_branch` | A branch com que as outras são comparadas: a de `origin/HEAD` ou, sem ele, `main` ou `master` |
| Branch antiga | `Branch::is_stale` | Branch sem commit nos últimos 90 dias; as outras são ativas |
| Distância | `Distance` | Quantos commits uma branch tem a mais (à frente) e a menos (atrás) que outra |
| Integrada | `Distance` com `ahead` zero | Branch sem nenhum commit que falte na padrão |
| Pasta nova | `untracked_folders` | Pasta em que o Git não acompanha nenhum arquivo |
| Última busca | `last_fetch` | Quando um `git fetch` rodou neste repositório pela última vez; uma busca do Grimm que falha não conta |
| Análises | `Insights` | O que o histórico dos últimos 360 dias diz do projeto |
| Período | `Insights::periods` | Janela de 30 dias; a última termina no fim do dia de hoje |
