#!/bin/bash
set -e

SCRIPT_DIR=$(dirname "$(readlink -f "$0")")
(cd "$SCRIPT_DIR" && cargo build --locked --quiet -p rgi_cli --bin rgi --target-dir target)
exec "$SCRIPT_DIR/target/debug/rgi" "$@"
