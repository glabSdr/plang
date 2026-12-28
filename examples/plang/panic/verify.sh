#!/bin/sh
# Runs main.out and checks its stdout, stderr and exit code.
cd "$(dirname "$0")" || exit 1

expected=$(cat <<'END'
before
number must be positive
exit code: 1
END
)
actual=$(./main.out 2>&1; echo "exit code: $?")

if [ "$actual" = "$expected" ]; then
    echo "panic: OK"
else
    echo "panic: FAILED"
    echo "--- expected"
    echo "$expected"
    echo "--- actual"
    echo "$actual"
    exit 1
fi
