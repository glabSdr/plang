#!/bin/sh
# Runs main.out and checks its output and exit code.
cd "$(dirname "$0")" || exit 1

expected=$(cat <<'END'
bits: ok
smaller: ok
quotient: ok
vector: ok
exit code: 0
END
)
actual=$(./main.out; echo "exit code: $?")

if [ "$actual" = "$expected" ]; then
    echo "inline_assembly: OK"
else
    echo "inline_assembly: FAILED"
    echo "--- expected"
    echo "$expected"
    echo "--- actual"
    echo "$actual"
    exit 1
fi
