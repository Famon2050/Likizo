.PHONY: install dev build deb test lint audit check clean icons install-deb

install:
	pnpm install --frozen-lockfile

dev:
	pnpm tauri dev

build:
	pnpm tauri build

deb:
	pnpm tauri build --bundles deb
	@ls -lh src-tauri/target/release/bundle/deb/*.deb

test:
	pnpm typecheck
	cd src-tauri && cargo test --quiet

lint:
	pnpm typecheck
	cd src-tauri && cargo clippy --all-targets -- -D warnings

audit:
	cd src-tauri && cargo audit

check: lint test audit

install-deb:
	sudo apt install -y ./src-tauri/target/release/bundle/deb/Likizo_*_amd64.deb

icons:
	pnpm tauri icon assets/app-icon.svg

clean:
	rm -rf node_modules dist src-tauri/target
