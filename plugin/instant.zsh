typeset -g _yamato_instant_file=''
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
    # A download waits until the line editor starts.
    _yamato_locate found || return 0
  fi
  if ! _yamato_same_context; then
    _yamato_env=$_yamato_current_env
    _yamato_items=$_yamato_current_items
    ((++_yamato_context))
  fi
  _yamato_connect $REPLY
  # Only the line editor reads the backend later, so send the request now.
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
  # \e[0A still moves up one line on some terminals.
  ((! lines)) || print -rn -- $'\r\e['$lines'A'
  print -rn -- $'\r\e[J'
  if [[ -s $_yamato_instant_file ]]; then
    text=$(<$_yamato_instant_file)
    print -r -- $text
  fi
  zmodload -F zsh/files b:zf_rm 2>/dev/null && zf_rm -f -- $_yamato_instant_file
}
