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
    # With found, only report a binary that is already installed.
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
