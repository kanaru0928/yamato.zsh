yamato.plugin.zsh: $(wildcard plugin/*.zsh) $(wildcard crates/xtask/src/*.rs)
	cargo run -q -p xtask -- build-plugin

.PHONY: check
check:
	cargo run -q -p xtask -- build-plugin --check
