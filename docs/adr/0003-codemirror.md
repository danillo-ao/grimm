# 0003: CodeMirror 6 no editor de merge

**Contexto.** O painel de resultado precisa ser editável, com sintaxe, e desfazer junto o texto e o estado dos chunks.

**Decisão.** Três editores CodeMirror 6. O cálculo dos chunks é do núcleo em Rust; o estado de cada chunk durante a edição fica em um `StateField`, em `apps/desktop/src/merge/model.ts`.

**Consequências.** A regra de aplicar um lado existe no núcleo (CLI, composição de uma vez) e no front (edição incremental). Os testes das duas citam as mesmas specs.
