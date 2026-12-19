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
curl -fsSL "$base/compacks-$t.tar.gz" | tar -xz -C "$dir"
chmod +x "$dir/compacks"
case ":$PATH:" in *":$dir:"*) ;; *) echo "compacks: add it to your PATH:  export PATH=\"$dir:\$PATH\"" ;; esac
[ "${COMPACKS_NO_INIT:-}" = 1 ] || "$dir/compacks" init
