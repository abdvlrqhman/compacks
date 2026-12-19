#!/bin/sh
# Compacks installer: curl -fsSL https://raw.githubusercontent.com/abdvlrqhman/compacks/main/install.sh | sh
# Puts the binary in ~/.compacks/bin, then wires every agent harness it finds (compacks init).
# COMPACKS_VERSION=v0.1.0 pins a version; COMPACKS_NO_INIT=1 skips the wiring.
set -eu
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) t=x86_64-unknown-linux-musl ;;
  Linux-aarch64|Linux-arm64) t=aarch64-unknown-linux-musl ;;
  Darwin-x86_64) t=x86_64-apple-darwin ;;
  Darwin-arm64) t=aarch64-apple-darwin ;;
  *) echo "compacks: no prebuilt binary for $(uname -sm); use: cargo install --git https://github.com/abdvlrqhman/compacks" >&2; exit 1 ;;
esac
v="${COMPACKS_VERSION:-latest}"
if [ "$v" = latest ]; then base="https://github.com/abdvlrqhman/compacks/releases/latest/download"; else base="https://github.com/abdvlrqhman/compacks/releases/download/$v"; fi
dir="$HOME/.compacks/bin"
mkdir -p "$dir"
echo "compacks: downloading $t…"
if ! curl -fsSL "$base/compacks-$t.tar.gz" 2>/dev/null | tar -xz -C "$dir" 2>/dev/null; then
  # A private repository only serves releases to signed-in clients: use the GitHub CLI if it is there.
  command -v gh >/dev/null 2>&1 || { echo "compacks: download failed (a private repository needs the GitHub CLI signed in)" >&2; exit 1; }
  tmp=$(mktemp -d)
  if [ "$v" = latest ]; then gh release download -R abdvlrqhman/compacks -p "compacks-$t.tar.gz" -D "$tmp"; else gh release download "$v" -R abdvlrqhman/compacks -p "compacks-$t.tar.gz" -D "$tmp"; fi
  tar -xzf "$tmp/compacks-$t.tar.gz" -C "$dir"
  rm -r "$tmp"
fi
chmod +x "$dir/compacks"
# Put it on PATH for new shells (once), the way rustup and bun do.
case ":$PATH:" in
  *":$dir:"*) ;;
  *)
    case "${SHELL:-}" in
      */zsh) rc="$HOME/.zshrc"; line="export PATH=\"$dir:\$PATH\"" ;;
      */fish) rc="$HOME/.config/fish/conf.d/compacks.fish"; line="fish_add_path $dir" ;;
      */bash) rc="$HOME/.bashrc"; line="export PATH=\"$dir:\$PATH\"" ;;
      *) rc="$HOME/.profile"; line="export PATH=\"$dir:\$PATH\"" ;;
    esac
    mkdir -p "$(dirname "$rc")"
    grep -qs "$dir" "$rc" || printf '\n# compacks\n%s\n' "$line" >> "$rc"
    echo "compacks: added to PATH in $rc (open a new terminal, or run: $line)"
    ;;
esac
[ "${COMPACKS_NO_INIT:-}" = 1 ] || "$dir/compacks" init
