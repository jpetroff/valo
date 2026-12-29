# Shortcuts for the valo workspace. `make` (or `make help`) lists them.
#
# Crates: compiler/ (valo), vm/ (valo-vm), tooling/lsp (valo-lsp),
# tooling/dap (valo-dap). VS Code extension: tooling/vscode. Docs site: web/.

SHELL := bash
.DEFAULT_GOAL := help

CARGO   ?= cargo
NPM     ?= npm
EXT_DIR := tooling/vscode
EXT_VERSION = $(shell node -p "require('./$(EXT_DIR)/package.json').version")
VSIX     = $(EXT_DIR)/valo-$(EXT_VERSION).vsix

# VS Code CLI: `code` when on PATH (local VS Code, or the integrated terminal of
# a Remote-SSH window); otherwise the newest VS Code Server's `code-server`,
# which installs extensions headlessly on this machine. Override: make CODE=...
CODE ?= $(or $(shell command -v code 2>/dev/null),\
             $(shell ls -td $(HOME)/.vscode-server/cli/servers/Stable-*/server/bin/code-server 2>/dev/null | head -1),\
             code)

# Optional arguments: make test-golden FILTER=floor, make run FILE=examples/test.vl
FILTER ?=
FILE   ?= examples/test.vl

.PHONY: help
help: ## List targets
	@awk 'BEGIN {FS = ":.*## "} /^##@/ {printf "\n\033[1m%s\033[0m\n", substr($$0, 5)} \
	  /^[a-zA-Z0-9_-]+:.*## / {printf "  \033[36m%-16s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

##@ Build and install

.PHONY: build release check run install install-lsp install-dap uninstall
build: ## Debug build of every crate (target/debug/)
	$(CARGO) build --workspace

release: ## Release build of every crate (target/release/)
	$(CARGO) build --workspace --release

check: ## Type-check every crate and test without building binaries
	$(CARGO) check --workspace --all-targets

run: ## Run a program: make run FILE=path/to/file.vl
	$(CARGO) run -q --bin valo -- $(FILE)

install: ## cargo install valo, valo-vm, valo-lsp, valo-dap into ~/.cargo/bin
	$(CARGO) install --locked --path compiler
	$(CARGO) install --locked --path vm
	$(CARGO) install --locked --path tooling/lsp
	$(CARGO) install --locked --path tooling/dap

install-lsp: ## cargo install only valo-lsp
	$(CARGO) install --locked --path tooling/lsp

install-dap: ## cargo install only valo-dap
	$(CARGO) install --locked --path tooling/dap

uninstall: ## Remove the installed binaries from ~/.cargo/bin
	-$(CARGO) uninstall valo-compiler valo-vm valo-lsp valo-dap

##@ Which valo is on PATH (edits a marked block at the end of ~/.bashrc)

# The block prepends target/release or target/debug to PATH, so it wins over
# ~/.cargo/bin for valo, valo-vm, valo-lsp and valo-dap. Override: VALO_PROFILE=...
VALO_PROFILE ?= $(HOME)/.bashrc

# $(1): directory to put first on PATH; empty removes the block only.
define valo_path
	@touch "$(VALO_PROFILE)"
	@sed -i '/^# >>> valo-path >>>$$/,/^# <<< valo-path <<<$$/d' "$(VALO_PROFILE)"
	@$(if $(1),printf '%s\n' '# >>> valo-path >>>' '# Set by `make $@` in $(CURDIR). `make default-path` removes it.' 'export PATH="$(1):$$PATH"' '# <<< valo-path <<<' >> "$(VALO_PROFILE)",true)
	@$(if $(1),test -x "$(1)/valo" || echo "Note: $(1)/valo does not exist yet: build it first.")
endef

.PHONY: release-path debug-path default-path
release-path: ## Put target/release/ first on PATH (in new shells)
	$(call valo_path,$(CURDIR)/target/release)
	@echo "valo -> $(CURDIR)/target/release. Run 'source $(VALO_PROFILE)' or open a new terminal."

debug-path: ## Put target/debug/ first on PATH (in new shells)
	$(call valo_path,$(CURDIR)/target/debug)
	@echo "valo -> $(CURDIR)/target/debug. Run 'source $(VALO_PROFILE)' or open a new terminal."

default-path: ## Remove the PATH override: back to the installed ~/.cargo/bin binaries
	$(call valo_path,)
	@echo "PATH override removed from $(VALO_PROFILE). Open a new terminal (this shell keeps its PATH)."

##@ Test and quality

.PHONY: test test-consumer test-builds test-compiler test-vm test-tooling test-golden test-prettier bless snap-update fmt fmt-check clippy lint ci doc
test: ## Run all tests
	$(CARGO) test --workspace

test-consumer: ## Build a Rust application that embeds Valo, run it on its own (PROFILE=release)
	embed/tests/consumer/verify.sh

# Per package: with --workspace, Cargo gives every crate the features that any
# of them asks for, and nothing is left out.
CAPS := cache stdin fs env tty proc task net js time random json regex-perf regex-unicode
test-builds: ## Custom builds: tests with no features, type-check with each alone
	$(CARGO) test -p valo-vm --no-default-features
	$(CARGO) test -p valo-compiler --no-default-features --lib
	$(CARGO) test -p valo-embed --no-default-features
	$(CARGO) test -p valo-embed --features compile
	set -e; for f in $(CAPS); do echo "== $$f"; \
	  $(CARGO) check -q -p valo-compiler --no-default-features --features $$f; done

test-compiler: ## Tests of the compiler crate only
	$(CARGO) test -p valo-compiler

test-vm: ## Tests of the VM crate only
	$(CARGO) test -p valo-vm

test-tooling: ## Tests of valo-lsp and valo-dap
	$(CARGO) test -p valo-lsp -p valo-dap

test-golden: ## Golden tests (optionally FILTER=name)
	VALO_GOLDEN=$(FILTER) $(CARGO) test -p valo-compiler --test golden

test-prettier: ## Tests of tooling/prettier-plugin-valo (needs Node.js; runs target/debug/valo)
	$(CARGO) build -q --bin valo
	cd tooling/prettier-plugin-valo && $(NPM) install --no-fund --no-audit && $(NPM) test

bless: ## Regenerate golden .stderr/exit files, then review `git diff`
	VALO_BLESS=1 VALO_GOLDEN=$(FILTER) $(CARGO) test -p valo-compiler --test golden

snap-update: ## Accept all insta snapshot changes, then review `git diff`
	INSTA_UPDATE=always $(CARGO) test --workspace

fmt: ## Format all Rust code
	$(CARGO) fmt --all

fmt-check: ## Fail if any Rust code is not formatted
	$(CARGO) fmt --all --check

clippy: ## Lint with clippy, warnings are errors
	$(CARGO) clippy --workspace --all-targets -- -D warnings

lint: fmt-check clippy ## fmt-check + clippy

ci: fmt-check clippy test ## Everything CI would check

doc: ## Build and open the API docs
	$(CARGO) doc --workspace --no-deps --open

##@ VS Code extension (LSP + debugger)

.PHONY: vscode ext-deps ext-package ext-install ext-uninstall tooling-debug
vscode: tooling-debug install-lsp install-dap ext-package ext-install ## Full refresh: build LSP+DAP, install them, package and install the extension
	@echo "Done. In VS Code run 'Developer: Reload Window' (or 'Valo: Restart Language Server')."

tooling-debug: ## Debug build of valo-lsp/valo-dap (the extension prefers these inside a checkout)
	$(CARGO) build -p valo-lsp -p valo-dap

ext-deps: $(EXT_DIR)/node_modules/.package-lock.json ## Install the extension's npm packages

$(EXT_DIR)/node_modules/.package-lock.json: $(EXT_DIR)/package.json $(EXT_DIR)/package-lock.json
	cd $(EXT_DIR) && $(NPM) ci
	@touch $@

ext-package: ext-deps ## Package the extension as a .vsix
	cd $(EXT_DIR) && $(NPM) run package

ext-install: ## Install the packaged .vsix into VS Code (overwrites the same version)
	@test -f $(VSIX) || { echo "$(VSIX) not found: run 'make ext-package' first"; exit 1; }
	"$(CODE)" --install-extension $(VSIX) --force

ext-uninstall: ## Remove the extension from VS Code
	"$(CODE)" --uninstall-extension valo-lang.valo

##@ Documentation site (web/)

WEB_DIR := web
# Every installed Spark UI component: the folders with an index.ts. The others
# (_spark, collection, presence, ...) are shared code that components bring along.
SPARK_UI = $(patsubst $(WEB_DIR)/src/lib/components/ui/%/index.ts,@spark/%-svelte,\
             $(wildcard $(WEB_DIR)/src/lib/components/ui/*/index.ts))

.PHONY: web-ui-update
web-ui-update: ## Update all installed Spark UI components and the default theme (overwrites local edits, no prompts)
	cd $(WEB_DIR) && $(NPM) run ui -- --yes --overwrite @spark/spark-styles @spark/spark-theme-default $(SPARK_UI)

##@ Housekeeping

.PHONY: clean clean-ext serena
clean: ## Remove cargo build output
	$(CARGO) clean

clean-ext: ## Remove the extension's node_modules and .vsix files
	rm -rf $(EXT_DIR)/node_modules $(EXT_DIR)/*.vsix

serena: ## Start the Serena MCP server on port 9121
	ulimit -c 0; uvx --from git+https://github.com/oraios/serena serena start-mcp-server --transport streamable-http --port 9121 --project-from-cwd --context claude-code
