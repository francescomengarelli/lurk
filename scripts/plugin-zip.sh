#!/usr/bin/env bash
# Zip the Claude plugin for upload to claude.ai or Claude Desktop (Customize > Plugins > Upload).
# Symlinks are followed, so the shared skills/ folder goes in as real files (docs/agents/plugin.md).
# Usage: plugin-zip.sh (from anywhere in the repo; packages plugins/claude)
set -euo pipefail

if ! command -v bsdtar >/dev/null; then
    echo "error: bsdtar isn't installed; it comes with libarchive (pacman -S libarchive," >&2
    echo "  apt install libarchive-tools, brew install libarchive)" >&2
    exit 1
fi

root="$(git rev-parse --show-toplevel)"
name="$(sed -n 's/.*"name": *"\([^"]*\)".*/\1/p' "$root/plugins/claude/.claude-plugin/plugin.json" | head -1)"
out="$root/dist/$name-claude-plugin.zip"

mkdir -p "$root/dist"
rm -f "$out"
cd "$root/plugins/claude"
shopt -s dotglob
bsdtar --format zip -c -L -f "$out" -- *
echo "$out"
