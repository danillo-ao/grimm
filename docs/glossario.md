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
