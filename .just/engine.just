engine:
	cargo build --locked --release -p rgi_engine_lr2 -p rgi_engine_beatoraja --target wasm32-unknown-unknown --target-dir target
	cd target/wasm32-unknown-unknown/release && for engine in rgi_engine_lr2 rgi_engine_beatoraja; do cp "$engine.wasm" "$engine.rgengine" || exit 1; done

[positional-arguments]
bench *ARGS:
	cargo bench --locked -p rgi_engine --bench lr2 -- "$@"
