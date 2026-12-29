# Regras para agentes neste repositório

Grimm (Git Review, Integration & Merge Manager): CLI e app desktop (macOS, Windows, Linux) sobre o mesmo núcleo.

## 1. Specs mandam

- Leia a spec em [specs/](specs/README.md) antes de escrever código. Sem spec para o pedido, escreva a spec primeiro.
- Spec na `main` é imutável, exceto a linha `Status`. Mudança de comportamento é spec nova com `Altera:` ou `Substitui:`. O mesmo vale para [docs/adr/](docs/adr/README.md).
- Todo critério de aceite (`CA-xx`) tem um teste que cita o id: `spec_0003_ca_02_...`. Os marcados como *verificação manual* são a exceção.

## 2. Arquitetura

- Clean Architecture + DDD por bounded context: `crates/grimm-core/src/contexts/<contexto>/{domain,application,infrastructure}.rs`.
- Dependências apontam para dentro: `domain` não conhece as outras camadas nem faz I/O; `application` só conhece `domain` e define as portas; `infrastructure` implementa as portas. O teste `tests/architecture.rs` verifica.
- Um contexto não importa outro. Quem compõe contextos é a apresentação: `apps/cli` e `apps/desktop`.
- Regra de negócio fica no núcleo. CLI e desktop só traduzem entrada e saída.
- Vocabulário: [docs/glossario.md](docs/glossario.md).

## 3. Invariantes

- O Grimm abre vários projetos e atua em **um** por vez, o projeto ativo.
- O editor nunca grava sobre um arquivo que mudou desde que foi lido ([SPEC-0003](specs/SPEC-0003-conflitos-de-merge.md), CA-06).
- Credencial embutida em URL de remote nunca é exibida.

## 4. Interface

- Antes de **qualquer** decisão de design, invoque **sempre**: `design-taste-frontend`, `emil:animate`, `emil:improve-animations`, `emil:find-animation-opportunities`, `ui-ux-pro-max:design` e `hallmark`.
- Decisões vigentes em [DESIGN.md](DESIGN.md). Cor, fonte e espaçamento só por token de `apps/desktop/src/tokens.rs`.
- Ícones: Hugeicons. A marca sai de `assets/`; não redesenhe.

## 5. Build e release

- Tudo local, pelo `Makefile` e pelo `gh`: macOS em um Mac, Windows em uma máquina Windows. Sem CI de build. Ver [SPEC-0005](specs/SPEC-0005-build-e-release.md).

## 6. Idioma

- Documentação, commits e textos do produto: português do Brasil. Identificadores e comentários no código: inglês.
