typeset -g _yamato_time _yamato_time_key _yamato_cached_time
typeset -gA _yamato_enabled
typeset -ga _yamato_sources
typeset -g _yamato_segment _yamato_base_prompt
typeset -g _yamato_env _yamato_items _yamato_current_env _yamato_current_items
typeset -gi _yamato_context=0 _yamato_command=0 _yamato_new_prompt=0
typeset -gi _yamato_prompt_checked=0 _yamato_suppress_value=0 _yamato_status=0
typeset -gi _yamato_requested=0

_yamato_render() {
  ((_yamato_suppress_value)) && return 0
  [[ $PROMPT == *"$_yamato_segment"* ]] || return 0
  local _yamato_next previous=$_yamato_display
  _yamato_layout "${2:-cached}"
  [[ $previous != "$_yamato_display" || $_yamato_next != "$_yamato_segment" ]] || return 0
  PROMPT=${PROMPT/"$_yamato_segment"/"$_yamato_next"}
  _yamato_segment=$_yamato_next
  if [[ $1 == redraw ]] && ((! _yamato_waiting)); then
    zle reset-prompt
  fi
}

_yamato_resize() {
  [[ $CONTEXT == start ]] && ((COLUMNS != _yamato_columns)) || return 0
  emulate -L zsh
  _yamato_same_context && _yamato_render redraw
  return 0
}

_yamato_preexec() {
  ((++_yamato_command))
  _yamato_expires=()
}

_yamato_select_items() {
  local item
  _yamato_enabled=()
  for item in "${YAMATO_LEFT[@]}" "${YAMATO_RIGHT[@]}" "${YAMATO_INPUT[@]}"; do
    [[ -z $item ]] || _yamato_enabled[$item]=1
  done
  _yamato_sources=(directory tools)
  if ((_yamato_enabled[kubernetes])); then
    _yamato_sources+=(kubernetes)
  fi
}

# @inline
_yamato_check_items() {
  if [[ $_yamato_current_items != "${(j: :)YAMATO_LEFT} ${(j: :)YAMATO_RIGHT} ${(j: :)YAMATO_INPUT}" ]]; then
    _yamato_current_items="${(j: :)YAMATO_LEFT} ${(j: :)YAMATO_RIGHT} ${(j: :)YAMATO_INPUT}"
    _yamato_select_items
  fi
}

# Each field is nonempty. A bare name unsets an inherited variable, while
# NAME= sets an empty value. A second NUL terminates the complete request.
_yamato_same_context() {
  _yamato_check_items
  local -a fields=(
    "$PWD" "PATH${PATH+=$PATH}" "HOME${HOME+=$HOME}"
    "VIRTUAL_ENV${VIRTUAL_ENV+=$VIRTUAL_ENV}" "RUSTUP_TOOLCHAIN${RUSTUP_TOOLCHAIN+=$RUSTUP_TOOLCHAIN}"
    "PYENV_VERSION${PYENV_VERSION+=$PYENV_VERSION}" "JAVA_HOME${JAVA_HOME+=$JAVA_HOME}"
    "GOTOOLCHAIN${GOTOOLCHAIN+=$GOTOOLCHAIN}" "GIT_DIR${GIT_DIR+=$GIT_DIR}"
    "GIT_WORK_TREE${GIT_WORK_TREE+=$GIT_WORK_TREE}" "GIT_INDEX_FILE${GIT_INDEX_FILE+=$GIT_INDEX_FILE}"
  )
  ((! _yamato_enabled[kubernetes])) || fields+=("KUBECONFIG${KUBECONFIG+=$KUBECONFIG}")
  _yamato_current_env=${(pj:\0:)fields}$'\0'
  [[ $_yamato_env == "$_yamato_current_env" && $_yamato_items == "$_yamato_current_items" ]]
}

_yamato_set_context() {
  _yamato_env=$_yamato_current_env
  _yamato_items=$_yamato_current_items
  ((++_yamato_context))
  _yamato_value=()
  _yamato_expires=()
  _yamato_requested=0
}

_yamato_precmd() {
  # zsh passes each precmd hook the status of the last command.
  _yamato_status=$?
  emulate -L zsh
  ((! _yamato_reload)) || _yamato_load_config
  _yamato_time=''
  _yamato_new_prompt=1
  _yamato_prompt_checked=0
  _yamato_suppress_value=0
  _yamato_requested=0
  local _yamato_next mode=local
  # With no intervening hook, build the complete prompt just once.
  if [[ ${precmd_functions[-2]} == _yamato_precmd &&
    ${precmd_functions[-1]} == _yamato_finish_precmd ]]; then
    _yamato_prompt_checked=1
    if _yamato_same_context; then
      mode=cached
    fi
  else
    _yamato_check_items
  fi
  _yamato_layout "$mode"
  _yamato_segment=$_yamato_next
  PROMPT=$_yamato_segment
  if [[ $mode == cached ]]; then
    _yamato_prefetch
  elif ((_yamato_prompt_checked && _yamato_instant_pending)); then
    _yamato_prefetch initial
  fi
  _yamato_base_prompt=$PROMPT
  # Keep the instant prompt visible while waiting for startup replies.
  ((_yamato_instant_out < 0)) || _yamato_instant_finish
  return 0
}

_yamato_finish_precmd() {
  emulate -L zsh
  ((! _yamato_prompt_checked)) || return 0
  [[ ${precmd_functions[-1]} == _yamato_finish_precmd ]] || return 0
  _yamato_prompt_checked=1
  if [[ ! -o promptpercent && $PROMPT != "$_yamato_base_prompt" ]]; then
    _yamato_suppress_value=1
    return 0
  fi
  _yamato_suppress_value=0
  # ZLE paints before line-init. Only show a cached value once the last
  # hook has had a chance to change the environment.
  if _yamato_same_context; then
    _yamato_render
    _yamato_prefetch
  else
    _yamato_render initial local
    ((! _yamato_instant_pending)) || _yamato_prefetch initial
  fi
}

_yamato_line_init() {
  emulate -L zsh
  # Sample once per primary prompt, after all precmd hooks have run.
  [[ $CONTEXT == start ]] && ((_yamato_new_prompt)) || return 0
  _yamato_new_prompt=0
  _yamato_instant_pending=0
  if ((! _yamato_prompt_checked)); then
    if [[ ! -o promptpercent && $PROMPT != "$_yamato_base_prompt" ]]; then
      _yamato_suppress_value=1
    else
      _yamato_suppress_value=0
    fi
  fi
  # zsh snapshots the hook list. Move only our final check for next time.
  if [[ ${precmd_functions[-1]} != _yamato_finish_precmd ]]; then
    add-zsh-hook -d precmd _yamato_finish_precmd
    add-zsh-hook precmd _yamato_finish_precmd
  fi
  if ! _yamato_same_context; then
    _yamato_set_context
    _yamato_render redraw
  elif ((! _yamato_prompt_checked)); then
    _yamato_render redraw
  fi
  ((_yamato_requested)) || _yamato_request
}

_yamato_request() {
  local source
  ((_yamato_enabled[kubernetes])) || _yamato_state[kubernetes]=final
  for source in "${_yamato_sources[@]}"; do
    if ((EPOCHREALTIME * 1000 < ${_yamato_expires[$source]:-0})); then
      _yamato_state[$source]=final
    elif [[ -n ${_yamato_value[$source]} ]]; then
      _yamato_state[$source]=stale
    else
      _yamato_state[$source]=empty
    fi
  done
  _yamato_send
}

# ZLE paints the prompt before line-init. Wait briefly before that so a
# revalidated value can replace a stale one without a visible flicker.
_yamato_prefetch() {
  # Only the backend can tell which startup results still apply. Advance
  # the generation before draining replies for the previous context.
  [[ $1 != initial ]] || _yamato_set_context
  _yamato_requested=1
  _yamato_request
  local -F deadline=$((EPOCHREALTIME + 0.01)) left
  local -i _yamato_waiting=1
  # Replies that have already arrived need no wait, such as those requested
  # while the startup files ran.
  while [[ $1 != initial && -n $_yamato_active ]] && zselect -t 0 -r $_yamato_fd 2>/dev/null; do
    _yamato_receive $_yamato_fd 0
  done
  while [[ -n $_yamato_active && ($1 == initial || -n ${(M)_yamato_state:#stale}) ]]; do
    left=$((deadline - EPOCHREALTIME))
    ((left > 0)) || break
    _yamato_receive $_yamato_fd $left
  done
}
