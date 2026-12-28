#!/bin/sh
# Runs main.out and checks its stdout, stderr and exit code for several inputs.
cd "$(dirname "$0")" || exit 1

expected=$(cat <<'END'
accepted
exit code: 0
no input
exit code: 1
exit code: 1
forbidden input
exit code: 1
END
)
actual=$(
    printf 'text' | ./main.out; echo "exit code: $?"
    ./main.out </dev/null; echo "exit code: $?"
    printf '!' | ./main.out 2>/dev/null; echo "exit code: $?"
    printf '!' | ./main.out 2>&1; echo "exit code: $?"
)

if [ "$actual" = "$expected" ]; then
    echo "finish: OK"
else
    echo "finish: FAILED"
    echo "--- expected"
    echo "$expected"
    echo "--- actual"
    echo "$actual"
    exit 1
fi
