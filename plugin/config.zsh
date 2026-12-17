[[ -o interactive ]] || return 0
((${+_yamato_state})) && return 0

autoload -Uz add-zsh-hook add-zle-hook-widget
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
typeset -gA _yamato_state _yamato_value _yamato_expires
typeset -g _yamato_display _yamato_segment _yamato_base_prompt
typeset -g _yamato_env _yamato_items _yamato_current_env _yamato_current_items
typeset -ga _yamato_env_names=(
  PATH HOME VIRTUAL_ENV RUSTUP_TOOLCHAIN PYENV_VERSION JAVA_HOME GOTOOLCHAIN
  GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
)
typeset -gi _yamato_context=0 _yamato_command=0 _yamato_new_prompt=0
typeset -gi _yamato_columns=0 _yamato_prompt_checked=0 _yamato_suppress_value=0
typeset -gi _yamato_status=0
typeset -g _yamato_layout_key='' _yamato_layout_next=''
typeset -gi _yamato_fd=-1 _yamato_id=0 _yamato_ready=0 _yamato_sent=0
typeset -g _yamato_active='' _yamato_buffer='' _yamato_outbound=''
typeset -g _yamato_dir=${${(%):-%x}:A:h} _yamato_bin=''
