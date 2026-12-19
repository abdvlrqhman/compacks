#!/bin/sh
# Regenerates the CLI screenshots in assets/screens from the demo session (tests/fixtures).
set -eu
cd "$(dirname "$0")/.."
B=./target/release/compacks
export COLUMNS=100
export FORCE_COLOR=1 COLORTERM=truecolor COMPACKS_HOME=/tmp/compacks-shots
D=tests/fixtures/claude.jsonl
$B > /tmp/s-help.ansi
$B verify $D > /tmp/s-verify.ansi
$B pack $D --budget 1100 > /tmp/s-pack.ansi
$B search redis --transcript $D > /tmp/s-search.ansi
node scripts/termshot.mjs /tmp/s-help.ansi assets/screens/help.png "compacks --help" 82
node scripts/termshot.mjs /tmp/s-verify.ansi assets/screens/verify.png "compacks verify" 100
node scripts/termshot.mjs /tmp/s-pack.ansi assets/screens/pack.png "compacks pack --budget 1100" 100
node scripts/termshot.mjs /tmp/s-search.ansi assets/screens/search.png "compacks search redis" 100
