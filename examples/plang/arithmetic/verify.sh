#!/bin/sh
# Runs main.out and checks its output and exit code.
cd "$(dirname "$0")" || exit 1

expected=$(cat <<'END'
add: ok
sub: ok
mul: ok
div: ok
rem: ok
and: ok
or: ok
xor: ok
shl: ok
shr: ok
compound: ok
incdec: ok
exit code: 0
END
)
actual=$(./main.out; echo "exit code: $?")

if [ "$actual" = "$expected" ]; then
    echo "arithmetic: OK"
else
    echo "arithmetic: FAILED"
    echo "--- expected"
    echo "$expected"
    echo "--- actual"
    echo "$actual"
    exit 1
fi
