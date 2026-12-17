yamato.plugin.zsh: $(wildcard plugin/*.zsh) scripts/build-plugin.zsh
	zsh -f scripts/build-plugin.zsh

.PHONY: check
check:
	zsh -f scripts/build-plugin.zsh --check
