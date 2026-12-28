#!/bin/sh
# Runs main.out and checks its output and exit code.
cd "$(dirname "$0")" || exit 1

expected=$(cat <<'END'
print does not end the line, println does

hello, world

exit code: 0
END
)
actual=$(./main.out; echo "exit code: $?")

if [ "$actual" = "$expected" ]; then
    echo "print: OK"
else
    echo "print: FAILED"
    echo "--- expected"
    echo "$expected"
    echo "--- actual"
    echo "$actual"
    exit 1
fi
