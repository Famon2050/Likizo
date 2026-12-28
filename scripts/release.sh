#!/usr/bin/env bash
# Publishes a new version:  bash scripts/release.sh 1.2.1
# Sets the version everywhere, commits, tags and pushes. GitHub then builds and publishes it.
set -euo pipefail
cd "$(dirname "$0")/.."
v="${1:-}"
[[ "$v" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Give a version such as 1.2.1"; exit 1; }
sed -i "0,/\"version\": \"[^\"]*\"/s//\"version\": \"$v\"/" package.json src-tauri/tauri.conf.json
sed -i "0,/^version = \"[^\"]*\"/s//version = \"$v\"/" src-tauri/Cargo.toml
sed -i "/^name = \"likizo\"$/{n;s/^version = .*/version = \"$v\"/}" src-tauri/Cargo.lock
git add -A
git commit -m "Likizo $v"
git tag "v$v"
git push origin HEAD "v$v"
