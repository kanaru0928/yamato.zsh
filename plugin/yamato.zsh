[[ -o interactive ]] || return 0
((${+_yamato_state})) && return 0

autoload -Uz add-zsh-hook add-zle-hook-widget
# The backend converts yamato.toml into this script, so startup never parses
# TOML. Variables set before loading take precedence over the file.
typeset -g _yamato_config=${YAMATO_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/yamato}/config.zsh

# @modules

typeset -ga _yamato_preset=(${(k)parameters[(I)YAMATO_*]})
_yamato_load_config

zle -N _yamato_receive
zle -N _yamato_installed
add-zsh-hook preexec _yamato_preexec
add-zsh-hook precmd _yamato_precmd
add-zsh-hook precmd _yamato_finish_precmd
add-zle-hook-widget line-init _yamato_line_init
add-zle-hook-widget line-init _yamato_start
add-zle-hook-widget line-pre-redraw _yamato_resize
((! ${YAMATO_INSTANT:-0})) || _yamato_instant
