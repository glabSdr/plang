#!/bin/sh
# Runs main.out and checks its stdout, stderr and exit code.
cd "$(dirname "$0")" || exit 1

expected=$(cat <<'END'
0: red at 0
1: green at 3
2: blue at 8

1: green at 0
2: blue at 5

0: yellow at 9
Out of dynamic space max number
exit code: 1
END
)
actual=$(./main.out 2>&1; echo "exit code: $?")

if [ "$actual" = "$expected" ]; then
    echo "dynamic_space: OK"
else
    echo "dynamic_space: FAILED"
    echo "--- expected"
    echo "$expected"
    echo "--- actual"
    echo "$actual"
    exit 1
fi
