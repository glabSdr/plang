#!/bin/sh
# Runs main.out and checks its output and exit code.
cd "$(dirname "$0")" || exit 1

expected=$(cat <<'END'
6 stars: ******
1: *
2: **
3: ***
exit code: 3
END
)
actual=$(./main.out; echo "exit code: $?")

if [ "$actual" = "$expected" ]; then
    echo "local_instances: OK"
else
    echo "local_instances: FAILED"
    echo "--- expected"
    echo "$expected"
    echo "--- actual"
    echo "$actual"
    exit 1
fi
