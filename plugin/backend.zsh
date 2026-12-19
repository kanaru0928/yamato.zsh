typeset -gA _yamato_state _yamato_value _yamato_expires
typeset -gi _yamato_fd=-1 _yamato_id=0 _yamato_ready=0 _yamato_sent=0 _yamato_waiting=0
typeset -g _yamato_active='' _yamato_buffer='' _yamato_outbound=''

_yamato_disconnect() {
  zle -F $_yamato_fd
  zpty -d _yamato
  _yamato_fd=-1
  _yamato_active=''
  _yamato_buffer=''
  _yamato_outbound=''
}

_yamato_write() {
  [[ -n $_yamato_outbound ]] || return 0
  # syswrite counts bytes. Keep each chunk below the macOS PTY buffer and
  # wait for the reader to acknowledge the entire chunk before continuing.
  setopt localoptions
  unsetopt multibyte
  local -i written=0
  if ! syswrite -c written -o $_yamato_fd -- "${_yamato_outbound:0:768}"; then
    if ((written == 0)) && [[ $errnos[ERRNO] != (EAGAIN|EWOULDBLOCK) ]]; then
      _yamato_disconnect
      return
    fi
  fi
  ((_yamato_sent += written))
  _yamato_outbound=${_yamato_outbound:$written}
}

_yamato_send() {
  ((_yamato_fd >= 0)) && [[ -z $_yamato_active ]] || return 0
  [[ $_yamato_state[directory] != final || $_yamato_state[tools] != final || $_yamato_state[kubernetes] != final ]] || return 0
  _yamato_active="$_yamato_context $_yamato_command"
  ((++_yamato_id))
  _yamato_sent=0
  _yamato_outbound="$_yamato_id $_yamato_active $_yamato_items"$'\0'"$_yamato_env"$'\0'
  ((_yamato_ready)) || return 0
  _yamato_write
}

_yamato_accept() {
  local line=$1
  # The backend rewrote the configuration script. Apply it from the next
  # prompt instead of rearranging the current one.
  if [[ $line == config ]]; then
    _yamato_reload=1
    return
  fi
  if [[ $line == ready || $line == "+$_yamato_sent" ]]; then
    _yamato_ready=1
    _yamato_write
    return
  fi
  [[ -n $_yamato_active && ${line%% *} == $_yamato_id ]] || return 0
  local active=$_yamato_active
  [[ $line != "$_yamato_id done" ]] || _yamato_active=''
  [[ $CONTEXT == start ]] || ((_yamato_waiting)) || return 0
  _yamato_same_context || return 0
  if [[ $active != "$_yamato_context $_yamato_command" ]]; then
    _yamato_send
    return
  fi
  [[ -n $_yamato_active ]] || return 0
  if [[ $line != <->' '(directory|tools|kubernetes)' '<->$'\t'* ]]; then
    _yamato_disconnect
    return
  fi
  local header=${line%%$'\t'*} value=${line#*$'\t'}
  local source=${${header#* }%% *} expiry=${header##* }
  [[ $_yamato_state[$source] != final && $expiry != 0 ]] || return 0
  _yamato_state[$source]=final
  _yamato_expires[$source]=$expiry
  [[ ${_yamato_value[$source]} != "$value" ]] || return 0
  _yamato_value[$source]=$value
  _yamato_render redraw
}

_yamato_receive() {
  emulate -L zsh
  local chunk line
  local -i code=0
  # A second argument waits at most that many seconds; status 4 is a timeout.
  sysread -i "$1" -s 4096 ${2:+-t$2} chunk || code=$?
  if ((code == 0)); then
    _yamato_buffer+=$chunk
  elif ((code == 4)) || [[ $code == 2 && $errnos[ERRNO] == (EAGAIN|EWOULDBLOCK) ]]; then
    return 0
  else
    _yamato_disconnect
    return
  fi
  while [[ $_yamato_buffer == *$'\n'* ]]; do
    line=${_yamato_buffer%%$'\n'*}
    _yamato_buffer=${_yamato_buffer#*$'\n'}
    _yamato_accept "${line%$'\r'}"
  done
  if ((${#_yamato_buffer} > 32768)); then
    _yamato_disconnect
  fi
}

_yamato_connect() {
  local REPLY
  _yamato_bin=$1
  zpty -b _yamato 'exec "$_yamato_bin" "$_yamato_config" 2>/dev/null' 2>/dev/null || return 0
  _yamato_fd=$REPLY
  if ! zle -F -w $_yamato_fd _yamato_receive; then
    zpty -d _yamato
    _yamato_fd=-1
    return 0
  fi
  _yamato_send
}
