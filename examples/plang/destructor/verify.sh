#!/bin/sh
# Runs main.out and checks its output and exit code.
cd "$(dirname "$0")" || exit 1

expected=$(cat <<'END'
hello, world!
total: ok
cleared: ok
world!
world!
early return: ok
exit code: 0
END
)
actual=$(./main.out; echo "exit code: $?")

if [ "$actual" = "$expected" ]; then
    echo "destructor: OK"
else
    echo "destructor: FAILED"
    echo "--- expected"
    echo "$expected"
    echo "--- actual"
    echo "$actual"
    exit 1
fi
