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

# Expand $format with the NAME=VALUE pairs in $values into REPLY, using
# $value. Values are escaped, and their $ is hidden until the end, so a
# value is never parsed as a prompt sequence and never matches a later $name.
# @inline
_yamato_format() {
  for value in "${values[@]}"; do
    format=${format//\$${value%%=*}/${${${(V)value#*=}//\%/%%}//\$/$'\3'}}
  done
  REPLY=${format//$'\3'/\$}
}

# Expand a format and store it as the item KEY.
_yamato_add() {
  local key=$1 bg=$2 format=$3 value
  local -a values=("${@:4}")
  _yamato_format
  sections[$key]=$REPLY
  [[ ! -o promptpercent ]] || bgs[$key]=$bg
}

_yamato_sections() {
  local -a fields
  local field flags='' head='' lock='' dir name var format_var bg_var mark=$'\2'
  local format value
  local -a values
  local -i depth=$YAMATO_DIR_DEPTH ahead=0 behind=0
  ((depth >= 0)) || depth=0
  local spec="%${depth}~"
  dir=${(%)spec}
  if [[ $1 == cached ]]; then
    fields=("${(@ps:\t:)_yamato_value[directory]}")
    for field in "${fields[@]}"; do
      case $field in
        head=*) head=${field#head=} ;;
        dir=*) ((YAMATO_DIR_REPO)) && dir=${field#dir=} ;;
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
        _yamato_format
        git_status=$REPLY
      fi
      # The status is a prompt string, so insert it after the values are escaped.
      _yamato_add git "$YAMATO_GIT_BG" "${YAMATO_GIT_FORMAT//\$status/$mark}" branch=$head
      sections[git]=${sections[git]//$mark/$git_status}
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
      tools+=($name)
    done
  fi
  if ((lock)); then
    format=$YAMATO_DIR_LOCK_FORMAT values=()
    _yamato_format
    lock=$REPLY
  fi
  _yamato_add dir "$YAMATO_DIR_BG" "${YAMATO_DIR_FORMAT//\$lock/$mark}" path=$dir
  sections[dir]=${sections[dir]//$mark/$lock}
  if ((_yamato_status)); then
    _yamato_add arrow "$YAMATO_ARROW_BG" "$YAMATO_ARROW_ERROR_FORMAT"
  else
    _yamato_add arrow "$YAMATO_ARROW_BG" "$YAMATO_ARROW_FORMAT"
  fi
  [[ -z ${VIRTUAL_ENV-} ]] || _yamato_add venv "$YAMATO_VENV_BG" "$YAMATO_VENV_FORMAT" name=${VIRTUAL_ENV:t}
  return 0
}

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

_yamato_layout() {
  local -A sections bgs
  local -a tools
  local REPLY left right input
  local -i width=$((COLUMNS > 1 ? COLUMNS - 1 : 1)) left_width right_width
  local expand='' name
  [[ ! -o promptpercent ]] || expand=1
  _yamato_columns=$COLUMNS
  # Empty Enter repeats the same inputs, so reuse the last prompt for them.
  local key=$1$'\1'$COLUMNS$'\1'$_yamato_status$'\1'$options[promptpercent]
  key+=$options[promptbang]$options[promptsubst]$'\1'${(%):-%~}$'\1'${VIRTUAL_ENV-}
  key+=$'\1'$_yamato_value[directory]$'\1'$_yamato_value[tools]
  for name in ${(ko)parameters[(I)YAMATO_*]}; do
    key+=$'\1'$name=${(Pkvj:\2:)name}
  done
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
  if ((left_width + right_width + 1 <= width)) && [[ -n $right ]]; then
    left+="${(l:width - left_width - right_width:)}$right"
  elif ((left_width > width)); then
    if [[ -n $expand ]]; then
      left="%${width}<<$left%<<"
    else
      left=${(ml:$width:)left}
    fi
  fi
  REPLY=$input
  [[ -z $left ]] || REPLY=$left$'\n'$input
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
