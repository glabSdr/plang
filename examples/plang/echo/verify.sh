#!/bin/sh
# Runs main.out and checks its output and exit code.
cd "$(dirname "$0")" || exit 1

expected=$(cat <<'END'
first line
second line
exit code: 0
END
)
actual=$(printf 'first line\nsecond line\n' | ./main.out; echo "exit code: $?")

if [ "$actual" = "$expected" ]; then
    echo "echo: OK"
else
    echo "echo: FAILED"
    echo "--- expected"
    echo "$expected"
    echo "--- actual"
    echo "$actual"
    exit 1
fi
