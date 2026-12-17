[[ -o interactive ]] || return 0
((${+_yamato_state})) && return 0

autoload -Uz add-zsh-hook add-zle-hook-widget
# Layout and presentation are local, including the very first prompt.
((${+YAMATO_LEFT})) || typeset -ga YAMATO_LEFT=(dir git)
((${+YAMATO_RIGHT})) || typeset -ga YAMATO_RIGHT=(tools)
((${+YAMATO_INPUT})) || typeset -ga YAMATO_INPUT=(arrow)
typeset -g YAMATO_GIT_PREFIX=${YAMATO_GIT_PREFIX-'git:'}
typeset -gi YAMATO_DIR_DEPTH=${YAMATO_DIR_DEPTH-3}
typeset -gi YAMATO_DIR_REPO=${YAMATO_DIR_REPO-1}
typeset -gA _yamato_symbols=(
  ahead '⇡' behind '⇣' diverged '⇕' stash '$' conflict '='
  deleted '✘' renamed '»' modified '!' staged '+' untracked '?'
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
typeset -gi _yamato_fd=-1 _yamato_id=0 _yamato_ready=0 _yamato_sent=0
typeset -g _yamato_active='' _yamato_buffer='' _yamato_outbound=''
typeset -g _yamato_dir=${${(%):-%x}:A:h} _yamato_bin=''

_yamato_sections() {
  local -a fields
  local field flags='' depth=$YAMATO_DIR_DEPTH
  ((depth >= 0)) || depth=0
  local spec="%${depth}~"
  sections[dir]=${(%)spec}
  sections[arrow]='❯'
  if [[ $1 == cached ]]; then
    fields=("${(@ps:\t:)_yamato_value[directory]}")
    local lock=''
    for field in "${fields[@]}"; do
      case $field in
        head=*) sections[git]="$YAMATO_GIT_PREFIX${field#head=}" ;;
        dir=*) ((YAMATO_DIR_REPO)) && sections[dir]=${field#dir=} ;;
        lock) lock=' ' ;;
        ?*) flags+=${_yamato_symbols[$field]} ;;
      esac
    done
    sections[dir]+=$lock
    flags=${flags/⇡⇣/⇕}
    sections[git]+=${flags:+" [$flags]"}
    for field in "${(@ps:\t:)_yamato_value[tools]}"; do
      [[ $field == *=* ]] || continue
      sections[${field%%=*}]=${field/=/ v}
      sections[tools]+="${sections[tools]:+ }${field/=/ v}"
    done
  fi
  [[ -z ${VIRTUAL_ENV-} ]] || sections[venv]=${VIRTUAL_ENV:t}
  return 0
}

_yamato_join() {
  local item
  REPLY=''
  for item in "$@"; do
    [[ -n ${sections[$item]} ]] || continue
    REPLY+="${REPLY:+ }${sections[$item]}"
  done
  REPLY=${(V)REPLY}
}

_yamato_layout() {
  local -A sections
  local REPLY left right input
  local -i width=$((COLUMNS > 1 ? COLUMNS - 1 : 1))
  _yamato_columns=$COLUMNS
  _yamato_sections "$1"
  _yamato_join "${YAMATO_LEFT[@]}"
  left=$REPLY
  _yamato_join "${YAMATO_RIGHT[@]}"
  right=$REPLY
  _yamato_join "${YAMATO_INPUT[@]}"
  input="$REPLY "
  # ZLE's RPROMPT belongs to the input line. Pad the header in terminal
  # cells instead, dropping the right side before shortening the path.
  if ((${(m)#left} + ${(m)#right} + 1 <= width)) && [[ -n $right ]]; then
    local -i room=$((width - ${(m)#left}))
    left+="${(ml:$room:)right}"
  elif ((${(m)#left} > width)); then
    left=${(ml:$width:)left}
  fi
  REPLY=$input
  [[ -z $left ]] || REPLY=$left$'\n'$input
  [[ ! -o promptpercent ]] || REPLY=${REPLY//\%/%%}
  [[ ! -o promptbang ]] || REPLY=${REPLY//\!/!!}
  _yamato_display=$REPLY
  # With prompt_subst, only a fixed parameter reference enters the prompt
  # parser. Its value (including $(), backticks, etc.) is never re-evaluated.
  [[ ! -o promptsubst ]] || REPLY='${_yamato_display}'
  [[ ! -o promptpercent ]] || REPLY="%{%}$REPLY"
  _yamato_next=$REPLY
}

_yamato_render() {
  ((_yamato_suppress_value)) && return 0
  [[ $PROMPT == *"$_yamato_segment"* ]] || return 0
  local _yamato_next previous=$_yamato_display
  _yamato_layout "${2:-cached}"
  [[ $previous != "$_yamato_display" || $_yamato_next != "$_yamato_segment" ]] || return 0
  PROMPT=${PROMPT/"$_yamato_segment"/"$_yamato_next"}
  _yamato_segment=$_yamato_next
  if [[ $1 == redraw ]]; then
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

# Each field is nonempty. A bare name unsets an inherited variable, while
# NAME= sets an empty value. A second NUL terminates the complete request.
_yamato_same_context() {
  local key
  _yamato_current_items="${(j: :)YAMATO_LEFT} ${(j: :)YAMATO_RIGHT} ${(j: :)YAMATO_INPUT}"
  _yamato_current_env=$PWD$'\0'
  for key in "${_yamato_env_names[@]}"; do
    _yamato_current_env+=$key
    ((! ${+parameters[$key]})) || _yamato_current_env+="=${(P)key}"
    _yamato_current_env+=$'\0'
  done
  [[ $_yamato_env == "$_yamato_current_env" && $_yamato_items == "$_yamato_current_items" ]]
}

_yamato_precmd() {
  emulate -L zsh
  _yamato_new_prompt=1
  _yamato_prompt_checked=0
  _yamato_suppress_value=0
  local _yamato_next mode=local
  # With no intervening hook, build the complete prompt just once.
  if [[ ${precmd_functions[-2]} == _yamato_precmd &&
    ${precmd_functions[-1]} == _yamato_finish_precmd ]]; then
    _yamato_prompt_checked=1
    if _yamato_same_context; then
      mode=cached
    fi
  fi
  _yamato_layout "$mode"
  _yamato_segment=$_yamato_next
  PROMPT=$_yamato_segment
  _yamato_base_prompt=$PROMPT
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
  else
    _yamato_render initial local
  fi
}

_yamato_line_init() {
  emulate -L zsh
  # Sample once per primary prompt, after all precmd hooks have run.
  [[ $CONTEXT == start ]] && ((_yamato_new_prompt)) || return 0
  _yamato_new_prompt=0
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
    _yamato_env=$_yamato_current_env
    _yamato_items=$_yamato_current_items
    ((++_yamato_context))
    _yamato_value=()
    _yamato_expires=()
    _yamato_render redraw
  elif ((! _yamato_prompt_checked)); then
    _yamato_render redraw
  fi

  local source
  for source in directory tools; do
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

zle -N _yamato_receive
zle -N _yamato_installed
add-zsh-hook preexec _yamato_preexec
add-zsh-hook precmd _yamato_precmd
add-zsh-hook precmd _yamato_finish_precmd
add-zle-hook-widget line-init _yamato_line_init
add-zle-hook-widget line-init _yamato_start
add-zle-hook-widget line-pre-redraw _yamato_resize
