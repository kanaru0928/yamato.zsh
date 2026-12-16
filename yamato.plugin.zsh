[[ -o interactive ]] || return 0
(( ${+_yamato_state} )) && return 0

autoload -Uz add-zsh-hook add-zle-hook-widget
typeset -g _yamato_state=empty _yamato_value='' _yamato_expires=0
typeset -g _yamato_pwd _yamato_path _yamato_venv
typeset -gi _yamato_context=0 _yamato_command=0 _yamato_new_prompt=0
typeset -gi _yamato_fd=-1 _yamato_id=0
typeset -g _yamato_active='' _yamato_buffer=''

_yamato_render() {
  PROMPT="${1:+dummy:$1 }❯ "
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
  # ZLE paints once before line-init. Don't expose the previous value
  # while another precmd hook can still change the context.
  if [[ ${precmd_functions[-1]} == _yamato_precmd ]] && _yamato_same_context; then
    _yamato_render "$_yamato_value"
  else
    _yamato_render
  fi
}

_yamato_line_init() {
  emulate -L zsh
  # Sample once per primary prompt, after all precmd hooks have run.
  [[ $CONTEXT == start ]] && (( _yamato_new_prompt )) || return 0
  _yamato_new_prompt=0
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
  local previous=$PROMPT
  _yamato_render "$_yamato_value"
  [[ $PROMPT == "$previous" ]] || zle reset-prompt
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
  _yamato_render "$_yamato_value"
  zle reset-prompt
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
add-zle-hook-widget line-init _yamato_line_init
add-zle-hook-widget line-init _yamato_start
