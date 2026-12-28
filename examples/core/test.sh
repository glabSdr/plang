#!/bin/sh
# Rebuilds and verifies the examples of the core library, see examples/plang/test.sh.
#
# Usage: ./test.sh [example ...]      without arguments, all examples are tested

EXAMPLES=$(cd "$(dirname "$0")" && pwd) || exit 1
export EXAMPLES
exec "$EXAMPLES/../plang/test.sh" "$@"
