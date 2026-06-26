.DEFAULT_GOAL := help

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | \
		awk 'BEGIN {FS = ":.*?## "}; {printf "\033[36m%-22s\033[0m %s\n", $$1, $$2}'

dev: ## Launch Tauri app with hot reload (pre-flight checks + auto install)
	@./scripts/dev.sh

dev-isolated: ## Launch dev app with isolated port + data dir (coexists with installed app)
	@./scripts/dev-isolated.sh

build: ## Compile the Rust backend
	@cargo build

build-sidecar: ## Build agent-proxy-rust sidecar and copy to Tauri binaries dir
	@cd ../agent-proxy-rust && cargo build --release
	@$(MAKE) copy-sidecar

build-sidecar-debug: ## Build agent-proxy-rust sidecar (debug) and copy
	@cd ../agent-proxy-rust && cargo build
	@mkdir -p apps/desktop/src-tauri/binaries
	@cp -f ../agent-proxy-rust/target/debug/agent-proxy-rust-server \
		apps/desktop/src-tauri/binaries/agent-proxy-rust-server-$$(rustc -vV | awk '/^host:/{print $$2}')

copy-sidecar: ## Copy pre-built sidecar binary to Tauri binaries dir
	@mkdir -p apps/desktop/src-tauri/binaries
	@TARGET=$$(rustc -vV | awk '/^host:/{print $$2}'); \
	SRC="../agent-proxy-rust/target/release/agent-proxy-rust-server"; \
	DST="apps/desktop/src-tauri/binaries/agent-proxy-rust-server-$$TARGET"; \
	cp -f "$$SRC" "$$DST" && echo "sidecar: $$DST"

check: ## Fast compile check (no codegen)
	@cargo check --workspace --all-targets --all-features

frontend: ## Start Vite dev server only (no Rust)
	@cd apps/desktop && bun dev

frontend-build: ## Build React frontend for production
	@cd apps/desktop && bun install && bun run build

bundle: build-sidecar ## Build platform installer (dmg/msi/deb)
	@cd apps/desktop && bun tauri build

run: dev ## Alias for dev

test: ## Run tests with nextest
	@cargo nextest run --all-features

test-watch: ## Watch for changes and run tests (TDD mode)
	@cargo watch -x "nextest run --all-features"

fmt: ## Check code formatting with nightly rustfmt
	@cargo +nightly fmt -- --check

clippy: ## Lint with pedantic clippy rules
	@cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic

lint: fmt clippy ## Run fmt and clippy

audit: ## Run security audit (deps + supply chain)
	@cargo deny check
	@cargo audit
	@cargo vet check 2>/dev/null || echo "cargo-vet not configured; run 'cargo vet init' to set up"

install-tools: ## Install development toolchain
	@which bun >/dev/null 2>&1 || (echo "Install bun: curl -fsSL https://bun.sh/install | bash" && exit 1)
	@pip install pre-commit 2>/dev/null || echo "Install pre-commit manually"
	@cargo install cargo-deny --locked 2>/dev/null || true
	@cargo install cargo-audit --locked 2>/dev/null || true
	@cargo install cargo-nextest --locked 2>/dev/null || true
	@cargo install cargo-vet --locked 2>/dev/null || true
	@cargo install typos-cli 2>/dev/null || true
	@cargo install cargo-release --locked 2>/dev/null || true
	@which gitleaks >/dev/null 2>&1 || echo "Install gitleaks: https://github.com/gitleaks/gitleaks#installing"
	@cd apps/desktop && bun install
	@pre-commit install
	@echo "Run 'pre-commit run --all-files' to verify."

watch: ## Watch for changes and check (requires cargo-watch)
	@cargo watch -x check

bench: ## Run benchmarks
	@cargo bench --workspace

coverage: ## Generate test coverage report
	@cargo llvm-cov --html --open

docs: ## Generate and open API documentation
	@cargo doc --no-deps --open

release-dry-run: ## Preview release without executing
	@cargo release --dry-run

update-submodule: ## Update git submodules recursively
	@git submodule update --init --recursive --remote

check-agent-sync: ## Verify CLAUDE.md exists
	@test -f CLAUDE.md || { \
		echo "CLAUDE.md is required for project-level agent instructions."; \
		exit 1; \
	}

release: release-push ## Tag and publish a release (step 1: push + tag)
	@echo ""
	@echo "==> Step 1 完成: 代码已推送并创建 tag"
	@echo "==> 请等待 GitHub Actions CI 通过"
	@echo "==> 查看 CI 状态: gh run list --limit 1"
	@echo "==> CI 通过后执行: make release-publish"

release-push: ## Step 1: 创建 tag、生成 CHANGELOG、推送
	@cargo release tag --execute --no-confirm
	@git cliff -o CHANGELOG.md
	@git commit -a -n -m "chore: update CHANGELOG.md" || true
	@git push origin master --tags

release-publish: ## Step 2: 发布到 crates.io（CI 通过后执行）
	@cargo release push --execute --no-confirm

.PHONY: help dev dev-isolated build check frontend frontend-build bundle run test test-watch \
        fmt clippy lint audit install-tools watch bench coverage docs \
        release-dry-run update-submodule check-agent-sync release release-push release-publish
