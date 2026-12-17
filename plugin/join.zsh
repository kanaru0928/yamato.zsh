# Join items in order. Items with a background are drawn as Powerline
# segments: right-pointing dividers on the left, left-pointing on the right.
_yamato_join() {
  local side=$1 item bg='' previous='' sep=$YAMATO_SEPARATOR
  local -i started=0
  local -a keys
  shift
  for item in "$@"; do
    if [[ $item == tools ]]; then
      keys+=("${tools[@]}")
    else
      keys+=($item)
    fi
  done
  REPLY=''
  for item in "${keys[@]}"; do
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
