#!/bin/sh
# Runs main.out and checks its stdout, stderr and exit code.
cd "$(dirname "$0")" || exit 1

expected=$(cat <<'END'
abc
def
--
abc..
def..
.....
--
01
23
--
ab
--
ABC
--
AB
--
A
--
01
23
--
Out of table
exit code: 1
END
)
actual=$(./main.out 2>&1; echo "exit code: $?")

if [ "$actual" = "$expected" ]; then
    echo "core_table: OK"
else
    echo "core_table: FAILED"
    echo "--- expected"
    echo "$expected"
    echo "--- actual"
    echo "$actual"
    exit 1
fi
