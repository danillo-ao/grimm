# 0004: Desktop em Rust puro, com egui

Substitui a [0003](0003-codemirror.md) e a parte do desktop na [0001](0001-rust-e-tauri.md).

**Contexto.** O desktop era Tauri: Rust por trás, React e CodeMirror em um WebView. Eram duas linguagens e duas cadeias de build, a interface mudava com o WebView de cada sistema, e a regra de aceitar e ignorar um lado existia duas vezes. As opções em Rust eram egui, GPUI, iced e Slint.

**Decisão.** `apps/desktop` é um binário Rust só, com `eframe` e `egui`, e chama o `grimm-core` direto. O editor de merge é próprio, desenhado sobre o layout de texto do egui. O estado de cada chunk, a edição e o desfazer são domínio (`merge/domain/resolution.rs`). Destaque de sintaxe com `syntect` e as gramáticas do `two-face`; instaladores com o `cargo-packager`.

egui porque faixas, trechos recolhidos e rolagem casada são desenho livre por cima do texto, porque a interface inteira roda em teste sem abrir janela (`egui_kittest`) e porque expõe os controles ao leitor de tela (AccessKit). GPUI foi a segunda opção.

**Consequências.**

- Saem Node, pnpm, TypeScript e o WebView. A tela é a mesma nos três sistemas, e uma regra existe uma vez só.
- O que o navegador dava pronto passa a ser nosso: cursor, seleção, teclado e entrada por IME no editor.
- Fontes e ícones vão embutidos no binário. Alfabetos que as fontes não cobrem usam as do sistema.
- O egui muda de API entre versões menores: subir a versão é uma tarefa, não uma rotina.
