#!/bin/bash
# Couverture des tests, sans rien installer : les outils LLVM de la
# toolchain Rust suffisent (`rustup component add llvm-tools` s'ils manquent).
#
#   tools/coverage.sh                  tableau par fichier, le moins couvert d'abord
#   tools/coverage.sh src/editor.rs    lignes jamais exécutées de ce fichier
#
# Compile à part (target/coverage) : la construction ordinaire n'est pas refaite.
# Les lignes des modules de tests comptent aussi ; pas ce qu'exécute
# tests/cli.rs (main.rs), lancé dans un autre processus.
set -euo pipefail
cd "$(dirname "$0")/.."

host=$(rustc -vV | sed -n 's/^host: //p')
bin=$(rustc --print sysroot)/lib/rustlib/$host/bin
if [ ! -x "$bin/llvm-cov" ]; then
    echo "llvm-cov introuvable : rustup component add llvm-tools" >&2
    exit 1
fi
out=target/coverage
mkdir -p "$out"
rm -f "$out"/*.profraw

export RUSTFLAGS="-C instrument-coverage" CARGO_TARGET_DIR=$out
export LLVM_PROFILE_FILE="$PWD/$out/%p-%m.profraw"
mapfile -t tests < <(cargo test --no-run --lib --bins --message-format=json 2>/dev/null |
    sed -n 's/.*"executable":"\([^"]*\)".*/\1/p')
[ ${#tests[@]} -gt 0 ] || { echo "les tests ne compilent pas (cargo test)" >&2; exit 1; }
objects=()
for t in "${tests[@]}"; do
    "$t" --quiet >"$out/tests.log" 2>&1 || { cat "$out/tests.log" >&2; exit 1; }
    objects+=(-object "$t")
done
"$bin/llvm-profdata" merge -sparse "$out"/*.profraw -o "$out/tests.profdata"

common=(-instr-profile="$out/tests.profdata" "${objects[@]:1}")
if [ $# -gt 0 ]; then
    "$bin/llvm-cov" show "${common[@]}" --show-instantiations=false "$@" |
        grep -E '^ +[0-9]+\| +0\|' || echo "tout est exécuté"
else
    "$bin/llvm-cov" export "${common[@]}" -summary-only \
        --ignore-filename-regex='(/\.cargo/|/\.rustup/|/rustc/|/target/)' |
        python3 -c '
import json, os, sys
data = json.load(sys.stdin)["data"][0]
rows = [(f["summary"]["lines"], os.path.relpath(f["filename"])) for f in data["files"]]
for s, name in sorted(rows, key=lambda r: r[0]["percent"]):
    print("%6.1f %%  %5d / %-5d %s" % (s["percent"], s["covered"], s["count"], name))
t = data["totals"]["lines"]
print("%6.1f %%  %5d / %-5d TOTAL" % (t["percent"], t["covered"], t["count"]))'
fi
