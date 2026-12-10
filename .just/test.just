check:
	#!/bin/bash
	set -euo pipefail
	source .scripts/multi_evaluator.sh
	evaluate "just fmt-check"
	evaluate "cargo clippy --workspace --locked --quiet --all-targets -- -D warnings"
	evaluate "cargo machete"
	post_evaluate

fix:
	cargo clippy --workspace --fix --allow-dirty
	just fmt

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all --check

doctest:
	cargo test --locked --doc --workspace

[positional-arguments]
test-rust FILTER="*":
	#!/bin/bash
	set -euo pipefail
	if [[ "$1" == "*" ]]; then
		cargo nextest run --workspace --locked --cargo-quiet
	else
		cargo nextest run --workspace --locked --cargo-quiet -- "$1"
	fi

[positional-arguments]
test-rust-package PACKAGE FILTER="*":
	#!/bin/bash
	set -euo pipefail
	if [[ "$2" == "*" ]]; then
		cargo nextest run --locked --cargo-quiet -p "$1"
	else
		cargo nextest run --locked --cargo-quiet -p "$1" -- "$2"
	fi

[positional-arguments]
test FILTER="*":
	just test-rust "$1"

autofix:
	#!/bin/bash
	set -euo pipefail

	# Only generate a commit if the repo is clean
	SHOULD_COMMIT=0
	if [ -z "$(git status --porcelain)" ]; then
		SHOULD_COMMIT=1
	fi

	just fix

	if [ $SHOULD_COMMIT -eq 1 ]; then
		git add .
		git commit -m "chore: autofix"
	fi

[positional-arguments]
test-coverage FILTER="*":
	#!/bin/bash
	set -euo pipefail

	export CARGO_LLVM_COV_TARGET_DIRECTORY="target/llvm-cov-target"

	COVERAGE_DIR="target/llvm-cov"
	mkdir -p "${COVERAGE_DIR}"

	LLVM_COV_ARGS=(
		--no-clean
		--lcov --output-path "${COVERAGE_DIR}/lcov.info"
		--cargo-quiet
	)

	if [ "$1" = "*" ]; then
		cargo llvm-cov nextest --workspace "${LLVM_COV_ARGS[@]}"
	else
		cargo llvm-cov nextest --workspace "${LLVM_COV_ARGS[@]}" "$1"
	fi

	cargo llvm-cov report --html --output-dir "${COVERAGE_DIR}/html"

	echo
	echo "Coverage reports:"
	echo "  HTML: ${COVERAGE_DIR}/html/index.html"
	echo "  LCOV: ${COVERAGE_DIR}/lcov.info"
