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
  [[ $_yamato_state[directory] != final || $_yamato_state[tools] != final ]] || return 0
  _yamato_active="$_yamato_context $_yamato_command"
  ((++_yamato_id))
  _yamato_sent=0
  _yamato_outbound="$_yamato_id $_yamato_active $_yamato_items"$'\0'"$_yamato_env"$'\0'
  ((_yamato_ready)) || return 0
  _yamato_write
}

_yamato_accept() {
  local line=$1
  if [[ $line == ready || $line == "+$_yamato_sent" ]]; then
    _yamato_ready=1
    _yamato_write
    return
  fi
  [[ -n $_yamato_active && ${line%% *} == $_yamato_id ]] || return 0
  local active=$_yamato_active
  [[ $line != "$_yamato_id done" ]] || _yamato_active=''
  [[ $CONTEXT == start ]] && _yamato_same_context || return 0
  if [[ $active != "$_yamato_context $_yamato_command" ]]; then
    _yamato_send
    return
  fi
  [[ -n $_yamato_active ]] || return 0
  if [[ $line != <->' '(directory|tools)' '<->$'\t'* ]]; then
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
  if sysread -i "$1" -s 4096 chunk; then
    _yamato_buffer+=$chunk
  elif (($? == 2)) && [[ $errnos[ERRNO] == (EAGAIN|EWOULDBLOCK) ]]; then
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
  zpty -b _yamato 'exec "$_yamato_bin" 2>/dev/null' 2>/dev/null || return 0
  _yamato_fd=$REPLY
  if ! zle -F -w $_yamato_fd _yamato_receive; then
    zpty -d _yamato
    _yamato_fd=-1
    return 0
  fi
  _yamato_send
}

# A pinned release binary is downloaded in the background. The prompt keeps
# its local items until the download finishes, then connects.
_yamato_installed() {
  emulate -L zsh
  local line='' fd=$1
  read -r -u $fd line
  zle -F $fd
  exec {fd}<&-
  [[ $line == ok && -x $_yamato_bin ]] || return 0
  _yamato_connect $_yamato_bin
}

_yamato_locate() {
  local os=${${OSTYPE%%[^a-z]*}:l} line file
  local -a _yamato_assets fields
  local -i fd
  builtin source $_yamato_dir/assets.zsh 2>/dev/null
  for line in "${_yamato_assets[@]}"; do
    fields=(${=line})
    [[ $fields[1] == "$os" && $fields[2] == "$CPUTYPE" ]] || continue
    file=${YAMATO_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/yamato}
    file+=/yamato-$fields[3]-$os-$CPUTYPE
    if [[ -x $file ]]; then
      REPLY=$file
      return 0
    fi
    _yamato_bin=$file
    exec {fd}< <(zsh -f $_yamato_dir/install.zsh \
      https://github.com/kanaru0928/yamato.zsh/releases/download/$fields[3]/yamato-$os-$CPUTYPE \
      $fields[4] $file 2>/dev/null)
    zle -F -w $fd _yamato_installed
    return 1
  done
  # No release for this platform yet.
  REPLY=yamato
}

_yamato_start() {
  emulate -L zsh
  [[ $CONTEXT == start ]] || return 0
  local REPLY
  add-zle-hook-widget -d line-init _yamato_start
  zle -R
  zmodload zsh/zpty zsh/system zsh/datetime 2>/dev/null || return 0
  if [[ -n ${YAMATO_BIN-} ]]; then
    _yamato_connect $YAMATO_BIN
  elif _yamato_locate; then
    _yamato_connect $REPLY
  fi
}
