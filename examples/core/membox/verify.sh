#!/bin/sh
# Runs main.out and checks its stdout, stderr and exit code.
cd "$(dirname "$0")" || exit 1

expected=$(cat <<'END'
aabbbc.. used: 6
aabaac.. used: 6
baac.... used: 4
Out of dynamic space!
exit code: 1
END
)
actual=$(./main.out 2>&1; echo "exit code: $?")

if [ "$actual" = "$expected" ]; then
    echo "membox: OK"
else
    echo "membox: FAILED"
    echo "--- expected"
    echo "$expected"
    echo "--- actual"
    echo "$actual"
    exit 1
fi
