#!/bin/bash
set -e

cargo build --manifest-path ./transpile/Cargo.toml
cp ./transpile/target/debug/transpile ./transpiler
./transpiler "$@"