[positional-arguments]
rgi *ARGS:
	cargo run --locked --quiet --release -p rgi_cli --bin rgi -- "$@"

demo: engine
	just rgi eval fixtures/lr2/replay.rgi --chart fixtures/lr2/chart.bms --engine target/wasm32-unknown-unknown/release/rgi_engine_lr2.rgengine

cli-install:
	mkdir -p "$HOME/.local/bin"
	MSYS=winsymlinks ln -sfn "$(realpath cli.sh)" "$HOME/.local/bin/rgi"
