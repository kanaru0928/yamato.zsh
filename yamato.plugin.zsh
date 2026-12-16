[[ -o interactive ]] || return 0
(( ${+_yamato_state} )) && return 0

autoload -Uz add-zsh-hook add-zle-hook-widget
typeset -g _yamato_state=empty _yamato_value='' _yamato_expires=0
typeset -g _yamato_arrow _yamato_segment
typeset -g _yamato_base_prompt
typeset -g _yamato_pwd _yamato_path _yamato_venv
typeset -gi _yamato_context=0 _yamato_command=0 _yamato_new_prompt=0
typeset -gi _yamato_prompt_checked=0
typeset -gi _yamato_suppress_value=0
typeset -gi _yamato_fd=-1 _yamato_id=0
typeset -g _yamato_active='' _yamato_buffer=''

_yamato_render() {
  (( _yamato_suppress_value )) && return 0
  local next="${1:+dummy:$1 }$_yamato_arrow"
  [[ $next != "$_yamato_segment" && $PROMPT == *"$_yamato_segment"* ]] || return 0
  PROMPT=${PROMPT/"$_yamato_segment"/"$next"}
  _yamato_segment=$next
  if [[ $2 == redraw ]]; then
    zle reset-prompt
  fi
}

_yamato_preexec() {
  (( ++_yamato_command ))
  _yamato_expires=0
}

_yamato_same_context() {
  [[ $_yamato_pwd == "$PWD" && $_yamato_path == "$PATH" &&
     $_yamato_venv == "${VIRTUAL_ENV-}" ]]
}

_yamato_precmd() {
  emulate -L zsh
  _yamato_new_prompt=1
  _yamato_prompt_checked=0
  # An empty prompt escape distinguishes our arrow from another theme's.
  _yamato_arrow='❯ '
  if [[ -o promptpercent ]]; then
    _yamato_arrow="%{%}$_yamato_arrow"
  fi
  _yamato_segment=$_yamato_arrow
  PROMPT=$_yamato_segment
  _yamato_base_prompt=$PROMPT
}

_yamato_finish_precmd() {
  emulate -L zsh
  [[ ${precmd_functions[-1]} == _yamato_finish_precmd ]] || return 0
  _yamato_prompt_checked=1
  if [[ ! -o promptpercent && $PROMPT != $_yamato_base_prompt ]]; then
    _yamato_suppress_value=1
    return 0
  fi
  _yamato_suppress_value=0
  # ZLE paints before line-init. Only show a cached value once the last
  # hook has had a chance to change the environment.
  if _yamato_same_context; then
    _yamato_render "$_yamato_value"
  fi
}

_yamato_line_init() {
  emulate -L zsh
  # Sample once per primary prompt, after all precmd hooks have run.
  [[ $CONTEXT == start ]] && (( _yamato_new_prompt )) || return 0
  _yamato_new_prompt=0
  if (( ! _yamato_prompt_checked )); then
    if [[ ! -o promptpercent && $PROMPT != $_yamato_base_prompt ]]; then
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
    _yamato_pwd=$PWD
    _yamato_path=$PATH
    _yamato_venv=${VIRTUAL_ENV-}
    (( ++_yamato_context ))
    _yamato_value=''
  fi

  if [[ -z $_yamato_value ]]; then
    _yamato_state=empty
  elif (( EPOCHREALTIME * 1000 < _yamato_expires )); then
    _yamato_state=final
  else
    _yamato_state=stale
  fi
  _yamato_render "$_yamato_value" redraw
  _yamato_send
}

_yamato_disconnect() {
  zle -F $_yamato_fd
  zpty -d _yamato
  _yamato_fd=-1
  _yamato_active=''
  _yamato_buffer=''
}

_yamato_send() {
  # One outstanding request. The current context and command are the only
  # pending state, even when the child stops reading altogether.
  (( _yamato_fd >= 0 )) || return 0
  [[ -z $_yamato_active && $_yamato_state != final ]] || return 0
  _yamato_active="$_yamato_context $_yamato_command"
  (( ++_yamato_id ))
  syswrite -o $_yamato_fd "$_yamato_id $_yamato_active"$'\n' || _yamato_disconnect
}

_yamato_accept() {
  [[ -n $_yamato_active && $1 == $_yamato_id ]] || return 0
  local active=$_yamato_active
  _yamato_active=''
  # A widget can change the environment without going through precmd.
  [[ $CONTEXT == start ]] && _yamato_same_context || return 0
  if [[ $active != "$_yamato_context $_yamato_command" ]]; then
    _yamato_send
    return
  fi

  [[ $_yamato_state != final ]] || return 0
  _yamato_state=final
  _yamato_expires=$2
  [[ $_yamato_value != "$3" ]] || return 0
  _yamato_value=$3
  _yamato_render "$_yamato_value" redraw
}

_yamato_receive() {
  emulate -L zsh
  local chunk line IFS=' '
  if ! sysread -i "$1" -s 512 chunk; then
    _yamato_disconnect
    return
  fi
  _yamato_buffer+=$chunk
  while [[ $_yamato_buffer == *$'\n'* ]]; do
    line=${_yamato_buffer%%$'\n'*}
    _yamato_buffer=${_yamato_buffer#*$'\n'}
    line=${line%$'\r'}
    if [[ $line != <->' '<->' '<-> ]]; then
      _yamato_disconnect
      return
    fi
    _yamato_accept ${=line}
  done
  if (( ${#_yamato_buffer} > 80 )); then
    _yamato_disconnect
  fi
}

_yamato_start() {
  emulate -L zsh
  [[ $CONTEXT == start ]] || return 0
  local REPLY
  add-zle-hook-widget -d line-init _yamato_start
  zle -R
  zmodload zsh/zpty zsh/system zsh/datetime 2>/dev/null || return 0
  zpty -b _yamato 'exec "${YAMATO_BIN:-yamato}" 2>/dev/null' 2>/dev/null || return 0
  _yamato_fd=$REPLY
  if ! zle -F -w $_yamato_fd _yamato_receive; then
    zpty -d _yamato
    _yamato_fd=-1
    return 0
  fi
  _yamato_send
}

zle -N _yamato_receive
add-zsh-hook preexec _yamato_preexec
add-zsh-hook precmd _yamato_precmd
add-zsh-hook precmd _yamato_finish_precmd
add-zle-hook-widget line-init _yamato_line_init
add-zle-hook-widget line-init _yamato_start
