# Generated from plugin/*.zsh by `cargo xtask build-plugin`. Do not edit.
[[ -o interactive ]] || return 0
((${+_yamato_state})) && return 0

autoload -Uz add-zsh-hook add-zle-hook-widget
# The backend converts yamato.toml into this script, so startup never parses
# TOML. Variables set before loading take precedence over the file.
typeset -g _yamato_config=${YAMATO_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/yamato}/config.zsh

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

# Text attributes and %{...%} take no cells in the terminal.
typeset -g _yamato_zero='%([BSUbfksu]|([FK]|){*}|\{*%\})'

# Visible text of a prompt string. Pass expand to also apply escapes such
# as %n, which only run with prompt_percent.
_yamato_plain() {
  local text=${1//\%\%/$'\1'}
  text=${(S)text//$~_yamato_zero/}
  [[ -z $2 ]] || text=${(%)text}
  REPLY=${text//$'\1'/%}
}

# Expand a format and store it as the item KEY.
_yamato_add() {
  local key=$1 bg=$2 format=$3 value
  local -a values=("${@:4}")
  for value in "${values[@]}"; do
    format=${format//\$${value%%=*}/${${${(V)value#*=}//\%/%%}//\$/$'\3'}}
  done
  REPLY=${format//$'\3'/\$}
  sections[$key]=$REPLY
  [[ ! -o promptpercent ]] || bgs[$key]=$bg
}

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

# Each field is nonempty. A bare name unsets an inherited variable, while
# NAME= sets an empty value. A second NUL terminates the complete request.
_yamato_same_context() {
  if [[ $_yamato_current_items != "${(j: :)YAMATO_LEFT} ${(j: :)YAMATO_RIGHT} ${(j: :)YAMATO_INPUT}" ]]; then
    _yamato_current_items="${(j: :)YAMATO_LEFT} ${(j: :)YAMATO_RIGHT} ${(j: :)YAMATO_INPUT}"
    _yamato_select_items
  fi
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
    if [[ $_yamato_current_items != "${(j: :)YAMATO_LEFT} ${(j: :)YAMATO_RIGHT} ${(j: :)YAMATO_INPUT}" ]]; then
      _yamato_current_items="${(j: :)YAMATO_LEFT} ${(j: :)YAMATO_RIGHT} ${(j: :)YAMATO_INPUT}"
      _yamato_select_items
    fi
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

typeset -g _yamato_dir=${${(%):-%x}:A:h} _yamato_bin=''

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
    [[ $1 != found ]] || return 1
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
  ((_yamato_fd < 0)) || return 0
  zmodload zsh/zpty zsh/system zsh/datetime zsh/zselect 2>/dev/null || return 0
  if [[ -n ${YAMATO_BIN-} ]]; then
    _yamato_connect $YAMATO_BIN
  elif _yamato_locate; then
    _yamato_connect $REPLY
  fi
}

typeset -g _yamato_instant_file=''
typeset -gi _yamato_instant_pending=0
typeset -gi _yamato_instant_out=-1 _yamato_instant_err=-1 _yamato_instant_lines=0

# With YAMATO_INSTANT=1, paint the local items while the rest of the startup
# files run. Their output goes to a file until the first prompt, which erases
# this paint and writes the output above itself.
_yamato_instant() {
  emulate -L zsh
  # Skip zsh -c and scripts: their output must reach the terminal.
  ((! ${+ZSH_EXECUTION_STRING} && ! ${+ZSH_SCRIPT})) || return 0
  [[ -o zle && -t 0 && -t 1 && -t 2 && $TERM != dumb ]] || return 0
  local _yamato_next REPLY file=${TMPDIR:-/tmp}/yamato-instant.$$.$RANDOM
  local -i fd=-1
  # Never write through a file that someone else created.
  setopt noclobber
  { exec {fd}>$file; } 2>/dev/null || return 0
  unsetopt noclobber
  if [[ $_yamato_current_items != "${(j: :)YAMATO_LEFT} ${(j: :)YAMATO_RIGHT} ${(j: :)YAMATO_INPUT}" ]]; then
    _yamato_current_items="${(j: :)YAMATO_LEFT} ${(j: :)YAMATO_RIGHT} ${(j: :)YAMATO_INPUT}"
    _yamato_select_items
  fi
  _yamato_layout local
  REPLY=${(%%)_yamato_next}
  print -rn -- $REPLY
  REPLY=${REPLY//[^$'\n']/}
  _yamato_instant_lines=${#REPLY}
  _yamato_instant_file=$file
  exec {_yamato_instant_out}>&1 {_yamato_instant_err}>&2 1>&$fd 2>&$fd {fd}>&-
  # Fetch for the context at this point. If a later startup file changes it,
  # the first prompt discards the reply and requests again.
  zmodload zsh/zpty zsh/system zsh/datetime zsh/zselect 2>/dev/null || return 0
  if [[ -n ${YAMATO_BIN-} ]]; then
    REPLY=$YAMATO_BIN
  else
    _yamato_locate found || return 0
  fi
  _yamato_same_context || _yamato_set_context
  _yamato_connect $REPLY
  ((_yamato_fd < 0)) || _yamato_instant_pending=1
  local -F deadline=$((EPOCHREALTIME + 0.01)) left
  while ((_yamato_fd >= 0)) && { ((! _yamato_ready)) || [[ -n $_yamato_outbound ]]; }; do
    left=$((deadline - EPOCHREALTIME))
    ((left > 0)) || break
    _yamato_receive $_yamato_fd $left
  done
}

# Restore the terminal before the first prompt and replace the paint.
_yamato_instant_finish() {
  local text=''
  local -i lines=_yamato_instant_lines
  exec 1>&$_yamato_instant_out 2>&$_yamato_instant_err \
    {_yamato_instant_out}>&- {_yamato_instant_err}>&-
  _yamato_instant_out=-1 _yamato_instant_err=-1
  # Before precmd, zsh marks the partial line after the arrow, which leaves
  # the cursor on the next line.
  [[ ! -o promptcr || ! -o promptsp ]] || ((++lines))
  # \e[0A would still move up one line.
  ((! lines)) || print -rn -- $'\r\e['$lines'A'
  print -rn -- $'\r\e[J'
  if [[ -s $_yamato_instant_file ]]; then
    text=$(<$_yamato_instant_file)
    print -r -- $text
  fi
  zmodload -F zsh/files b:zf_rm 2>/dev/null && zf_rm -f -- $_yamato_instant_file
}

_yamato_sections() {
  local -a fields
  local field flags='' head='' lock='' dir name var format_var bg_var mark=$'\2'
  local format value
  local -a values
  local -i depth=$YAMATO_DIR_DEPTH ahead=0 behind=0 truncated=0
  if ((_yamato_enabled[dir])); then
    ((depth >= 0)) || depth=0
    local spec="%${depth}~" full='%~'
    dir=${(%)spec}
    # Both the depth limit and the repository root hide leading directories.
    [[ $dir == "${(%)full}" ]] || truncated=1
  fi
  if [[ $1 == cached ]]; then
    fields=("${(@ps:\t:)_yamato_value[directory]}")
    for field in "${fields[@]}"; do
      case $field in
        head=*) head=${field#head=} ;;
        dir=*) ((YAMATO_DIR_REPO)) && dir=${field#dir=} truncated=1 ;;
        lock) lock=1 ;;
        ahead) ahead=1 ;;
        behind) behind=1 ;;
        ?*) flags+=${YAMATO_GIT_SYMBOLS[$field]} ;;
      esac
    done
    if ((ahead && behind)); then
      flags=$YAMATO_GIT_SYMBOLS[diverged]$flags
    elif ((ahead)); then
      flags=$YAMATO_GIT_SYMBOLS[ahead]$flags
    elif ((behind)); then
      flags=$YAMATO_GIT_SYMBOLS[behind]$flags
    fi
    if [[ -n $head ]]; then
      local git_status=''
      if [[ -n $flags ]]; then
        format=$YAMATO_GIT_STATUS_FORMAT values=(flags=$flags)
        for value in "${values[@]}"; do
          format=${format//\$${value%%=*}/${${${(V)value#*=}//\%/%%}//\$/$'\3'}}
        done
        REPLY=${format//$'\3'/\$}
        git_status=$REPLY
      fi
      # The status is a prompt string, so insert it after the values are escaped.
      _yamato_add git "$YAMATO_GIT_BG" "${YAMATO_GIT_FORMAT//\$status/$mark}" branch=$head
      sections[git]=${sections[git]//$mark/$git_status}
    fi
    if [[ -n $_yamato_value[kubernetes] ]]; then
      fields=("${(@ps:\t:)_yamato_value[kubernetes]}")
      name=$fields[1]
      [[ -z $fields[2] ]] || name+=" ($fields[2])"
      _yamato_add kubernetes "$YAMATO_KUBERNETES_BG" "$YAMATO_KUBERNETES_FORMAT" name=$name context=$fields[1] namespace=$fields[2]
    fi
    local tool_text tool_bg restore='' group_bg='%k'
    if [[ -o promptpercent && -n $YAMATO_TOOL_BG ]]; then
      bgs[tools]=$YAMATO_TOOL_BG
      group_bg="%K{$YAMATO_TOOL_BG}"
    fi
    for field in "${(@ps:\t:)_yamato_value[tools]}"; do
      [[ $field == *=* ]] || continue
      name=${field%%=*}
      format_var=YAMATO_TOOL_FORMAT bg_var=YAMATO_TOOL_BG
      if [[ $name != *[^[:alnum:]_]* ]]; then
        var=YAMATO_${(U)name}
        ((! ${+parameters[${var}_FORMAT]})) || format_var=${var}_FORMAT
        ((! ${+parameters[${var}_BG]})) || bg_var=${var}_BG
      fi
      _yamato_add $name "${(P)bg_var}" "${(P)format_var}" name=$name version=${field#*=}
      ((_yamato_enabled[tools])) && [[ -n $REPLY ]] || continue
      # Replace the two inner padding spaces with the group separator.
      tool_text=$REPLY
      if [[ -n $sections[tools] ]]; then
        sections[tools]="${sections[tools]% }$restore$YAMATO_TOOL_SEPARATOR"
        tool_text=${tool_text# }
      fi
      restore=''
      if [[ -o promptpercent && $bg_var != YAMATO_TOOL_BG ]]; then
        tool_bg='%k'
        [[ -z $bgs[$name] ]] || tool_bg="%K{$bgs[$name]}"
        sections[tools]+=$tool_bg
        restore=$group_bg
      fi
      sections[tools]+=$tool_text
    done
    sections[tools]+=$restore
  fi
  if ((_yamato_enabled[dir])); then
    if ((lock)); then
      format=$YAMATO_DIR_LOCK_FORMAT values=()
      for value in "${values[@]}"; do
        format=${format//\$${value%%=*}/${${${(V)value#*=}//\%/%%}//\$/$'\3'}}
      done
      REPLY=${format//$'\3'/\$}
      lock=$REPLY
    fi
    ((! truncated)) || dir=$YAMATO_DIR_TRUNCATION_PREFIX$dir
    _yamato_add dir "$YAMATO_DIR_BG" "${YAMATO_DIR_FORMAT//\$lock/$mark}" path=$dir
    sections[dir]=${sections[dir]//$mark/$lock}
  fi
  if ((_yamato_enabled[arrow])); then
    if ((_yamato_status)); then
      _yamato_add arrow "$YAMATO_ARROW_BG" "$YAMATO_ARROW_ERROR_FORMAT"
    else
      _yamato_add arrow "$YAMATO_ARROW_BG" "$YAMATO_ARROW_FORMAT"
    fi
  fi
  if ((_yamato_enabled[os])); then
    local os=$OSTYPE symbol
    case $OSTYPE in
      darwin*) os=macOS symbol=$'\uf179' ;;
      linux*) os=Linux symbol=$'\uf17c' ;;
      *) symbol=$os ;;
    esac
    _yamato_add os "$YAMATO_OS_BG" "$YAMATO_OS_FORMAT" name=$os symbol=$symbol
  fi
  ((! _yamato_enabled[time])) || _yamato_add time "$YAMATO_TIME_BG" "$YAMATO_TIME_FORMAT" time=$_yamato_time
  if [[ -n $profile$region ]]; then
    local aws=${profile:-$region}
    [[ -z $profile || -z $region ]] || aws+=" ($region)"
    _yamato_add aws "$YAMATO_AWS_BG" "$YAMATO_AWS_FORMAT" name=$aws profile=$profile region=$region
  fi
  [[ -z $project ]] || _yamato_add gcloud "$YAMATO_GCLOUD_BG" "$YAMATO_GCLOUD_FORMAT" project=$project
  [[ -z $subscription ]] || _yamato_add azure "$YAMATO_AZURE_BG" "$YAMATO_AZURE_FORMAT" subscription=$subscription
  [[ -z $_yamato_enabled[venv] || -z ${VIRTUAL_ENV-} ]] || _yamato_add venv "$YAMATO_VENV_BG" "$YAMATO_VENV_FORMAT" name=${VIRTUAL_ENV:t}
  return 0
}

# Join items in order. Items with a background are drawn as Powerline
# segments: right-pointing dividers on the left, left-pointing on the right.
_yamato_join() {
  local side=$1 item bg='' previous='' sep=$YAMATO_SEPARATOR
  local -i started=0
  shift
  REPLY=''
  for item in "$@"; do
    [[ -n ${sections[$item]} ]] || continue
    bg=${bgs[$item]}
    if [[ $side == left ]]; then
      if [[ -n $previous && -n $bg ]]; then
        REPLY+="%F{$previous}%K{$bg}$YAMATO_LEFT_DIVIDER%f"
      elif [[ -n $previous ]]; then
        REPLY+="%k%F{$previous}$YAMATO_LEFT_DIVIDER%f$sep"
      elif [[ -n $bg ]]; then
        ((! started)) || REPLY+=$sep
        REPLY+="%K{$bg}"
      elif ((started)); then
        REPLY+=$sep
      fi
    else
      if [[ -n $previous && -n $bg ]]; then
        REPLY+="%F{$bg}%K{$previous}$YAMATO_RIGHT_DIVIDER%f%K{$bg}"
      elif [[ -n $previous ]]; then
        REPLY+="%k$sep"
      elif [[ -n $bg ]]; then
        ((! started)) || REPLY+=$sep
        REPLY+="%F{$bg}$YAMATO_RIGHT_DIVIDER%f%K{$bg}"
      elif ((started)); then
        REPLY+=$sep
      fi
    fi
    REPLY+=${sections[$item]}
    previous=$bg
    started=1
  done
  if [[ -n $previous && $side == left ]]; then
    REPLY+="%k%F{$previous}$YAMATO_LEFT_DIVIDER%f"
  elif [[ -n $previous ]]; then
    REPLY+='%k'
  fi
  [[ -o promptpercent ]] || _yamato_plain "$REPLY"
}

typeset -g _yamato_display _yamato_layout_key='' _yamato_layout_next=''
typeset -gi _yamato_columns=0
typeset -ga _yamato_tool_settings
typeset -g _yamato_tool_fields

# EPOCHSECONDS may be unset before zsh/datetime loads.
_yamato_clock() {
  local second=$EPOCHSECONDS clock='%D{%H:%M:%S}'
  local stamp="$second:${+TZ}:$TZ"
  if [[ -z $second || $stamp != "$_yamato_time_key" ]]; then
    _yamato_cached_time=${(%)clock}
    _yamato_time_key=$stamp
  fi
  _yamato_time=$_yamato_cached_time
}

_yamato_tool_keys() {
  local field name
  _yamato_tool_fields=$_yamato_value[tools]
  _yamato_tool_settings=()
  for field in "${(@ps:\t:)_yamato_tool_fields}"; do
    name=${field%%=*}
    [[ -n $name && $name != *[^[:alnum:]_]* ]] || continue
    _yamato_tool_settings+=(YAMATO_${(U)name}_FORMAT YAMATO_${(U)name}_BG)
  done
}

_yamato_layout() {
  local -A sections bgs
  local REPLY left right input
  local -i width=$((COLUMNS > 1 ? COLUMNS - 1 : 1)) left_width right_width
  local -i fill_width fixed count
  local expand='' name fill format value line
  local -a values
  [[ ! -o promptpercent ]] || expand=1
  _yamato_columns=$COLUMNS
  # Empty Enter repeats the same inputs, so reuse the last prompt for them.
  local key=$1$'\1'$COLUMNS$'\1'$_yamato_status$'\1'$options[promptpercent]
  key+=$options[promptbang]$options[promptsubst]
  local -a settings=(
    "${(j: :)YAMATO_LEFT}" "${(j: :)YAMATO_RIGHT}" "${(j: :)YAMATO_INPUT}"
    "$YAMATO_SEPARATOR" "$YAMATO_FILL" "$YAMATO_FILL_FORMAT" "$YAMATO_ADD_NEWLINE"
    "$YAMATO_LEFT_DIVIDER" "$YAMATO_RIGHT_DIVIDER"
  )
  local profile='' region='' project='' subscription=''
  if ((_yamato_enabled[dir])); then
    settings+=("${(%):-%~}" "$YAMATO_DIR_DEPTH" "$YAMATO_DIR_REPO" "$YAMATO_DIR_TRUNCATION_PREFIX"
      "$YAMATO_DIR_FORMAT" "$YAMATO_DIR_LOCK_FORMAT" "$YAMATO_DIR_BG")
  fi
  if ((_yamato_enabled[git])); then
    settings+=("$YAMATO_GIT_FORMAT" "$YAMATO_GIT_STATUS_FORMAT" "$YAMATO_GIT_BG" "${(@kv)YAMATO_GIT_SYMBOLS}")
  fi
  if ((_yamato_enabled[arrow])); then
    settings+=("$YAMATO_ARROW_FORMAT" "$YAMATO_ARROW_ERROR_FORMAT" "$YAMATO_ARROW_BG")
  fi
  if ((_yamato_enabled[venv])); then
    settings+=("$VIRTUAL_ENV" "$YAMATO_VENV_FORMAT" "$YAMATO_VENV_BG")
  fi
  if ((_yamato_enabled[os])); then
    settings+=("$OSTYPE" "$YAMATO_OS_FORMAT" "$YAMATO_OS_BG")
  fi
  if ((_yamato_enabled[time])); then
    [[ -n $_yamato_time ]] || _yamato_clock
    settings+=("$_yamato_time" "$YAMATO_TIME_FORMAT" "$YAMATO_TIME_BG")
  fi
  if ((_yamato_enabled[aws])); then
    profile=$AWS_PROFILE region=${AWS_REGION:-$AWS_DEFAULT_REGION}
    settings+=("$profile" "$region" "$YAMATO_AWS_FORMAT" "$YAMATO_AWS_BG")
  fi
  if ((_yamato_enabled[gcloud])); then
    project=${CLOUDSDK_CORE_PROJECT:-$GOOGLE_CLOUD_PROJECT}
    settings+=("$project" "$YAMATO_GCLOUD_FORMAT" "$YAMATO_GCLOUD_BG")
  fi
  if ((_yamato_enabled[azure])); then
    subscription=$AZURE_SUBSCRIPTION_ID
    settings+=("$subscription" "$YAMATO_AZURE_FORMAT" "$YAMATO_AZURE_BG")
  fi
  if ((_yamato_enabled[kubernetes])); then
    settings+=("$_yamato_value[kubernetes]" "$YAMATO_KUBERNETES_FORMAT" "$YAMATO_KUBERNETES_BG")
  fi
  settings+=("$_yamato_value[directory]" "$_yamato_value[tools]")
  if [[ -n $_yamato_value[tools] ]]; then
    [[ $_yamato_tool_fields == "$_yamato_value[tools]" ]] || _yamato_tool_keys
    settings+=("$YAMATO_TOOL_FORMAT" "$YAMATO_TOOL_BG" "$YAMATO_TOOL_SEPARATOR")
    for name in "${_yamato_tool_settings[@]}"; do
      settings+=("${+parameters[$name]}" "${(P)name}")
    done
  fi
  key+=${(pj:\0:)settings}
  if [[ $key == "$_yamato_layout_key" ]]; then
    _yamato_next=$_yamato_layout_next
    return
  fi
  _yamato_sections "$1"
  _yamato_join left "${YAMATO_LEFT[@]}"
  left=$REPLY
  REPLY=$left
  [[ -z $expand ]] || _yamato_plain "$left" 1
  left_width=${(m)#REPLY}
  _yamato_join right "${YAMATO_RIGHT[@]}"
  right=$REPLY
  REPLY=$right
  [[ -z $expand ]] || _yamato_plain "$right" 1
  right_width=${(m)#REPLY}
  _yamato_join left "${YAMATO_INPUT[@]}"
  input="$REPLY "
  # ZLE's RPROMPT belongs to the input line. Pad the header in terminal
  # cells instead, dropping the right side before shortening the path.
  # The gap repeats YAMATO_FILL inside YAMATO_FILL_FORMAT, and spaces fill
  # the cells too narrow for another repetition.
  fill=${YAMATO_FILL:- }
  fill_width=${(m)#fill}
  ((fill_width > 0)) || fill=' ' fill_width=1
  _yamato_plain "${YAMATO_FILL_FORMAT//\$fill/}" $expand
  fixed=${(m)#REPLY}
  if ((left_width + fixed + right_width + 1 <= width)) && [[ -n $right ]]; then
    count=$((width - left_width - right_width - fixed))
    line=${(pl:count / fill_width * $#fill::$fill:)}${(l:count % fill_width:)}
    format=$YAMATO_FILL_FORMAT values=("fill=$line")
    for value in "${values[@]}"; do
      format=${format//\$${value%%=*}/${${${(V)value#*=}//\%/%%}//\$/$'\3'}}
    done
    REPLY=${format//$'\3'/\$}
    [[ -o promptpercent ]] || _yamato_plain "$REPLY"
    left+=$REPLY$right
  elif ((left_width > width)); then
    if [[ -n $expand ]]; then
      left="%${width}<<$left%<<"
    else
      left=${(ml:$width:)left}
    fi
  fi
  REPLY=$input
  [[ -z $left ]] || REPLY=$left$'\n'$input
  # A blank line keeps prompts apart, even after repeated empty Enter.
  ((! YAMATO_ADD_NEWLINE)) || REPLY=$'\n'$REPLY
  [[ ! -o promptbang ]] || REPLY=${REPLY//\!/!!}
  _yamato_display=$REPLY
  # With prompt_subst, only a fixed parameter reference enters the prompt
  # parser. Its value (including $(), backticks, etc.) is never re-evaluated.
  [[ ! -o promptsubst ]] || REPLY='${_yamato_display}'
  [[ ! -o promptpercent ]] || REPLY="%{%}$REPLY"
  _yamato_next=$REPLY
  _yamato_layout_key=$key
  _yamato_layout_next=$REPLY
}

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
