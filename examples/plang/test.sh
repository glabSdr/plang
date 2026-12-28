#!/bin/sh
# Rebuilds and verifies the examples: main.p -> main.asm -> main.out -> verify.sh.
#
# Usage: ./test.sh [example ...]      without arguments, all examples are tested
#
# Set EXAMPLES to test another directory; examples/core/test.sh does this.
#
# The transpiler is built from source with cargo. Set PLANG to use another binary.
# main.asm is kept in the repository, so `git diff` shows changes in the output.

root=$(cd "$(dirname "$0")/../.." && pwd) || exit 1
fasm="$root/plang/fasmg.x64"
export INCLUDE="$root/plang/include"

if [ -z "$PLANG" ]; then
    cargo build --quiet --release --manifest-path "$root/plang/Cargo.toml" 2>/dev/null || {
        echo "cannot build the transpiler; run cargo build in $root/plang" >&2
        exit 1
    }
    PLANG="${CARGO_TARGET_DIR:-$root/plang/target}/release/plang"
fi

cd "${EXAMPLES:-$root/examples/plang}" || exit 1
[ $# -gt 0 ] || set -- */

failed=0
for name in "$@"; do
    name=${name%/}
    rm -f "$name/main.asm" "$name/main.out"
    if ! log=$("$PLANG" "$name/main.p" 2>&1); then
        echo "$name: FAILED to transpile"
        echo "$log"
        failed=$((failed + 1))
    elif ! log=$("$fasm" -n -i "include 'fasm2.inc'" "$name/main.asm" "$name/main.out" 2>&1); then
        echo "$name: FAILED to assemble"
        echo "$log"
        failed=$((failed + 1))
    else
        chmod +x "$name/main.out"
        "$name/verify.sh" || failed=$((failed + 1))
    fi
done

echo "$# tested, $failed failed"
[ "$failed" -eq 0 ]
