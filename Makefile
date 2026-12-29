# Grimm: local build and release (SPEC-0005, SPEC-0021 and SPEC-0022). Each installer is built on its own system.
# On Windows, run make from Git Bash.
SHELL := bash
.SHELLFLAGS := -euo pipefail -c
.DEFAULT_GOAL := help
.PHONY: help tools dev cli test check format background build release

RELEASE_REPO ?= danillo-ao/grimm
DESKTOP := apps/desktop
VERSION := $(shell cargo pkgid -p grimm-cli | sed 's/.*[\#@]//')
TRIPLE := $(shell rustc --print host-tuple)
BUNDLE := target/bundle
PACKAGER := target/tools/bin/cargo-packager
OUT := dist/$(VERSION)
CLI_DIR := target/release

ifeq ($(OS),Windows_NT)
  BUNDLES := nsis
  INSTALLERS := $(BUNDLE)/*_$(VERSION)_*-setup.exe
  EXE := .exe
else ifeq ($(shell uname -s),Darwin)
  BUNDLES := app,dmg
  INSTALLERS := $(BUNDLE)/*_$(VERSION)_*.dmg
  CLI_DIR := $(BUNDLE)/Grimm.app/Contents/MacOS
  SIGNED := $(GRIMM_SIGN_IDENTITY)$(GRIMM_NOTARY_PROFILE)
else
  BUNDLES := deb,appimage
  INSTALLERS := $(BUNDLE)/*_$(VERSION)_*.deb $(BUNDLE)/*_$(VERSION)_*.AppImage
endif

help: ## Lista os comandos
	@grep -E '^[a-z]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "  %-10s %s\n", $$1, $$2}'

tools: ## Instala em target/tools o empacotador usado pelo build
	cargo install --locked --root target/tools cargo-packager --version 0.11.8

dev: ## Abre o app desktop
	cargo build -p grimm-cli
	cargo run -p grimm-desktop

cli: ## Instala a CLI "grimm" a partir deste código
	cargo install --locked --path apps/cli

test: ## Testes do núcleo, da CLI e do desktop
	cargo test --workspace

check: test ## Testes, clippy e formatação
	cargo clippy --workspace --all-targets -- -D warnings
	cargo fmt --check

format: ## Formata o Rust
	cargo fmt

background: ## Regenera o fundo da janela do .dmg (só no macOS)
	swift $(DESKTOP)/dmg/render.swift

# The packager reads the identity only from its config, so the signed build passes the Cargo.toml one with it filled in.
# It notarizes the app but not the .dmg.
build: tools ## Gera em dist/<versão>/ o instalador e a CLI deste sistema
ifneq ($(SIGNED),)
	@: "$${GRIMM_SIGN_IDENTITY:?defina para assinar (SPEC-0022)}" "$${GRIMM_NOTARY_PROFILE:?defina para notarizar (SPEC-0022)}"
endif
	cargo build --locked --release -p grimm-cli -p grimm-desktop
ifneq ($(SIGNED),)
	config="$$(cargo metadata --locked --no-deps --format-version 1 | jq -c \
	  '.packages[] | select(.name == "grimm-desktop") | .metadata.packager + {version, description, "binaries-dir": "$(CURDIR)/target/release"} | .macos["signing-identity"] = env.GRIMM_SIGN_IDENTITY')"; \
	cd $(DESKTOP); \
	APPLE_KEYCHAIN_PROFILE="$$GRIMM_NOTARY_PROFILE" $(CURDIR)/$(PACKAGER) \
	  --config "$$config" --formats $(BUNDLES) --out-dir $(CURDIR)/$(BUNDLE)
	xcrun notarytool submit $(INSTALLERS) --keychain-profile "$$GRIMM_NOTARY_PROFILE" --wait
	xcrun stapler staple $(INSTALLERS)
else
	$(PACKAGER) --release -p grimm-desktop --formats $(BUNDLES) --out-dir $(CURDIR)/$(BUNDLE)
endif
	mkdir -p $(OUT)
	cp $(INSTALLERS) $(OUT)/
	tar -czf $(OUT)/grimm-cli_$(VERSION)_$(TRIPLE).tar.gz -C $(CLI_DIR) grimm$(EXE)
	ls -lh $(OUT)

release: ## Publica este sistema na release v<versão> de RELEASE_REPO
	@die() { echo "release: $$*" >&2; exit 1; }; \
	[[ "$$(uname -s)" != Darwin || -n "$(SIGNED)" ]] || \
	  die "defina GRIMM_SIGN_IDENTITY e GRIMM_NOTARY_PROFILE para assinar (SPEC-0022)"; \
	tag="v$(VERSION)"; \
	[[ -z "$$(git status --porcelain)" ]] || die "há mudanças não commitadas"; \
	[[ "$$(git branch --show-current)" == main ]] || die "a release sai da main"; \
	git fetch --quiet --tags origin main; \
	[[ "$$(git rev-parse HEAD)" == "$$(git rev-parse origin/main)" ]] || die "a main local difere da origin/main"; \
	if git rev-parse -q --verify "refs/tags/$$tag" >/dev/null; then \
	  [[ "$$(git rev-parse "$$tag^{commit}")" == "$$(git rev-parse HEAD)" ]] || \
	    die "a tag $$tag aponta para outro commit; suba a versão no Cargo.toml"; \
	fi; \
	[[ "$$(gh repo view $(RELEASE_REPO) --json isEmpty -q .isEmpty)" == false ]] || \
	  die "$(RELEASE_REPO) não existe ou está vazio"
	$(MAKE) check
	$(MAKE) build
	@tag="v$(VERSION)"; \
	[[ -z "$$(git status --porcelain)" ]] || { echo "release: o build alterou arquivos versionados" >&2; exit 1; }; \
	git rev-parse -q --verify "refs/tags/$$tag" >/dev/null || git tag -a "$$tag" -m "Grimm $(VERSION)"; \
	git push origin "refs/tags/$$tag"; \
	gh release view "$$tag" -R $(RELEASE_REPO) >/dev/null 2>&1 || \
	  gh release create "$$tag" -R $(RELEASE_REPO) --title "Grimm $(VERSION)" --notes "Grimm $(VERSION)"; \
	gh release upload "$$tag" $(OUT)/* -R $(RELEASE_REPO) --clobber
