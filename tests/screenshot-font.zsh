#!/usr/bin/env zsh
# Optional local font for the PTY screenshots. Keep its license and icon credits.
set -eu
cd "${0:A:h:h}"
mkdir -p target/screenshot-font
cd target/screenshot-font

if [[ ! -f JetBrainsMono.zip ]]; then
  gh release download v3.5.1 --repo ryanoasis/nerd-fonts --pattern JetBrainsMono.zip
fi
digest=fab782a66f7d3019da64f6572db9fc5d3a4bcb19f9fa13e2d8a62e3693d6396e
if (($+commands[sha256sum])); then
  print "$digest  JetBrainsMono.zip" | sha256sum -c -
else
  print "$digest  JetBrainsMono.zip" | shasum -a 256 -c -
fi
unzip -o JetBrainsMono.zip JetBrainsMonoNerdFontMono-Regular.ttf OFL.txt README.md
