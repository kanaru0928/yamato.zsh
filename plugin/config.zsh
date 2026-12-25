typeset -gA _yamato_applied
typeset -gi _yamato_reload=0

_yamato_defaults() {
  # Layout and presentation are local, including the very first prompt.
  ((${+YAMATO_LEFT})) || typeset -ga YAMATO_LEFT=(os dir git)
  ((${+YAMATO_RIGHT})) || typeset -ga YAMATO_RIGHT=(tools aws gcloud azure kubernetes time)
  ((${+YAMATO_INPUT})) || typeset -ga YAMATO_INPUT=(arrow)
  typeset -gi YAMATO_DIR_DEPTH=${YAMATO_DIR_DEPTH-3}
  typeset -gi YAMATO_DIR_REPO=${YAMATO_DIR_REPO-1}
  typeset -g YAMATO_DIR_TRUNCATION_PREFIX=${YAMATO_DIR_TRUNCATION_PREFIX-''}
  typeset -gi YAMATO_ADD_NEWLINE=${YAMATO_ADD_NEWLINE-1}
  # Formats are prompt strings. Each $name is replaced by an escaped value.
  typeset -g YAMATO_DIR_FORMAT=${YAMATO_DIR_FORMAT-'%B%F{cyan}$path%f%b$lock'}
  typeset -g YAMATO_DIR_LOCK_FORMAT=${YAMATO_DIR_LOCK_FORMAT-' %F{red}[ro]%f'}
  typeset -g YAMATO_GIT_FORMAT=${YAMATO_GIT_FORMAT-'%B%F{magenta}git:$branch%f%b$status'}
  typeset -g YAMATO_GIT_STATUS_FORMAT=${YAMATO_GIT_STATUS_FORMAT-' %B%F{red}[$flags]%f%b'}
  typeset -g YAMATO_TOOL_FORMAT=${YAMATO_TOOL_FORMAT-'%B%F{yellow}$name v$version%f%b'}
  typeset -g YAMATO_TOOL_SEPARATOR=${YAMATO_TOOL_SEPARATOR-' '}
  typeset -g YAMATO_VENV_FORMAT=${YAMATO_VENV_FORMAT-'%F{green}$name%f'}
  typeset -g YAMATO_OS_BG=${YAMATO_OS_BG-${YAMATO_DIR_BG:+white}}
  typeset -g YAMATO_TIME_BG=${YAMATO_TIME_BG-${YAMATO_TOOL_BG:+white}}
  local os_format='%B%F{cyan}$name%f%b' time_format='%B%F{yellow}$time%f%b'
  if [[ -n $YAMATO_OS_BG ]]; then
    os_format=' %F{black}$symbol%f '
  elif [[ $YAMATO_DIR_FORMAT == *$'\uf07b'* ]]; then
    os_format='%B%F{cyan}$symbol%f%b'
  fi
  typeset -g YAMATO_OS_FORMAT=${YAMATO_OS_FORMAT-$os_format}
  if [[ -n $YAMATO_TIME_BG ]]; then
    time_format=$' %F{black}\U000f0150 $time%f '
  elif [[ $YAMATO_OS_FORMAT == *'$symbol'* ]]; then
    time_format=$'%B%F{yellow}\U000f0150 $time%f%b'
  fi
  typeset -g YAMATO_TIME_FORMAT=${YAMATO_TIME_FORMAT-$time_format}
  typeset -g YAMATO_AWS_FORMAT=${YAMATO_AWS_FORMAT-'%F{yellow}aws:$name%f'}
  typeset -g YAMATO_GCLOUD_FORMAT=${YAMATO_GCLOUD_FORMAT-'%F{blue}gcp:$project%f'}
  typeset -g YAMATO_AZURE_FORMAT=${YAMATO_AZURE_FORMAT-'%F{cyan}azure:$subscription%f'}
  typeset -g YAMATO_KUBERNETES_FORMAT=${YAMATO_KUBERNETES_FORMAT-'%F{cyan}k8s:$name%f'}
  typeset -g YAMATO_ARROW_FORMAT=${YAMATO_ARROW_FORMAT-'%B%F{green}❯%f%b'}
  typeset -g YAMATO_ARROW_ERROR_FORMAT=${YAMATO_ARROW_ERROR_FORMAT-'%B%F{red}❯%f%b'}
  typeset -g YAMATO_SEPARATOR=${YAMATO_SEPARATOR-' '}
  typeset -g YAMATO_FILL=${YAMATO_FILL-' '}
  typeset -g YAMATO_FILL_FORMAT=${YAMATO_FILL_FORMAT-'$fill'}
  typeset -g YAMATO_LEFT_DIVIDER=${YAMATO_LEFT_DIVIDER-''}
  typeset -g YAMATO_RIGHT_DIVIDER=${YAMATO_RIGHT_DIVIDER-''}
  # Keys set before loading take precedence over the defaults.
  typeset -gA YAMATO_GIT_SYMBOLS=(
    ahead '⇡' behind '⇣' diverged '⇕' stash '$' conflict '='
    deleted '✘' renamed '»' modified '!' staged '+' untracked '?'
    ${YAMATO_GIT_SYMBOLS+"${(@kv)YAMATO_GIT_SYMBOLS}"}
  )
}

# Applies the configuration script and the defaults. On a reload, only the
# values yamato set itself are replaced, so variables the user set before or
# after loading keep their values.
_yamato_load_config() {
  local name
  _yamato_reload=0
  for name in ${(k)_yamato_applied}; do
    if [[ ${(Pkvj:\2:)name} == "$_yamato_applied[$name]" ]]; then
      unset $name
    else
      _yamato_preset+=($name)
    fi
  done
  [[ ! -r $_yamato_config ]] || builtin source $_yamato_config
  _yamato_defaults
  _yamato_applied=()
  for name in ${(k)parameters[(I)YAMATO_*]}; do
    ((${_yamato_preset[(Ie)$name]})) || _yamato_applied[$name]=${(Pkvj:\2:)name}
  done
}
