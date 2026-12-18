[[ -o interactive ]] || return 0
((${+_yamato_state})) && return 0

autoload -Uz add-zsh-hook add-zle-hook-widget
# The backend converts yamato.toml into this script, so startup never parses
# TOML. Variables set before loading take precedence over the file.
typeset -g _yamato_config=${YAMATO_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/yamato}/config.zsh
[[ ! -r $_yamato_config ]] || builtin source $_yamato_config
# Layout and presentation are local, including the very first prompt.
((${+YAMATO_LEFT})) || typeset -ga YAMATO_LEFT=(dir git)
((${+YAMATO_RIGHT})) || typeset -ga YAMATO_RIGHT=(tools)
((${+YAMATO_INPUT})) || typeset -ga YAMATO_INPUT=(arrow)
typeset -gi YAMATO_DIR_DEPTH=${YAMATO_DIR_DEPTH-3}
typeset -gi YAMATO_DIR_REPO=${YAMATO_DIR_REPO-1}
# Formats are prompt strings. Each $name is replaced by an escaped value.
typeset -g YAMATO_DIR_FORMAT=${YAMATO_DIR_FORMAT-'%B%F{cyan}$path%f%b$lock'}
typeset -g YAMATO_DIR_LOCK_FORMAT=${YAMATO_DIR_LOCK_FORMAT-' %F{red}%f'}
typeset -g YAMATO_GIT_FORMAT=${YAMATO_GIT_FORMAT-'%B%F{magenta}git:$branch%f%b$status'}
typeset -g YAMATO_GIT_STATUS_FORMAT=${YAMATO_GIT_STATUS_FORMAT-' %B%F{red}[$flags]%f%b'}
typeset -g YAMATO_TOOL_FORMAT=${YAMATO_TOOL_FORMAT-'%B%F{yellow}$name v$version%f%b'}
typeset -g YAMATO_VENV_FORMAT=${YAMATO_VENV_FORMAT-'%F{green}$name%f'}
typeset -g YAMATO_ARROW_FORMAT=${YAMATO_ARROW_FORMAT-'%B%F{green}❯%f%b'}
typeset -g YAMATO_ARROW_ERROR_FORMAT=${YAMATO_ARROW_ERROR_FORMAT-'%B%F{red}❯%f%b'}
typeset -g YAMATO_SEPARATOR=${YAMATO_SEPARATOR-' '}
typeset -g YAMATO_LEFT_DIVIDER=${YAMATO_LEFT_DIVIDER-''}
typeset -g YAMATO_RIGHT_DIVIDER=${YAMATO_RIGHT_DIVIDER-''}
# Keys set before loading take precedence over the defaults.
typeset -gA YAMATO_GIT_SYMBOLS=(
  ahead '⇡' behind '⇣' diverged '⇕' stash '$' conflict '='
  deleted '✘' renamed '»' modified '!' staged '+' untracked '?'
  ${YAMATO_GIT_SYMBOLS+"${(@kv)YAMATO_GIT_SYMBOLS}"}
)

# @modules

zle -N _yamato_receive
zle -N _yamato_installed
add-zsh-hook preexec _yamato_preexec
add-zsh-hook precmd _yamato_precmd
add-zsh-hook precmd _yamato_finish_precmd
add-zle-hook-widget line-init _yamato_line_init
add-zle-hook-widget line-init _yamato_start
add-zle-hook-widget line-pre-redraw _yamato_resize
