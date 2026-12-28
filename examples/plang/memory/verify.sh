#!/bin/sh
# Runs main.out and checks its output and exit code.
cd "$(dirname "$0")" || exit 1

expected=$(cat <<'END'
total: ok
last: ok
ones: ok
Copied text
exit code: 0
END
)
actual=$(./main.out; echo "exit code: $?")

if [ "$actual" = "$expected" ]; then
    echo "memory: OK"
else
    echo "memory: FAILED"
    echo "--- expected"
    echo "$expected"
    echo "--- actual"
    echo "$actual"
    exit 1
fi
