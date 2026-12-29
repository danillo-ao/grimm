# 0001: Núcleo em Rust, CLI com clap e desktop com Tauri

**Contexto.** CLI e desktop precisam das mesmas regras em três sistemas, com instalador pequeno.

**Decisão.** Um crate `grimm-core` com os contextos Workspace, Repository e Merge. `apps/cli` e `apps/desktop/src-tauri` são só apresentação. A interface do desktop é React com Vite.

**Consequências.** Uma regra é escrita e testada uma vez. O domínio usa só `std`, `serde` (derivar `Serialize`) e `similar` (algoritmo de diff puro). O WebView muda por sistema, então a interface precisa ser conferida em cada um.
