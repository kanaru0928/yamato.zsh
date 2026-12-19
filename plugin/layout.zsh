typeset -g _yamato_display _yamato_layout_key='' _yamato_layout_next=''
typeset -gi _yamato_columns=0

_yamato_layout() {
  local -A sections bgs
  local -a tools
  local REPLY left right input
  local -i width=$((COLUMNS > 1 ? COLUMNS - 1 : 1)) left_width right_width
  local -i fill_width fixed count
  local expand='' name fill format value line
  local -a values
  [[ ! -o promptpercent ]] || expand=1
  _yamato_columns=$COLUMNS
  # Empty Enter repeats the same inputs, so reuse the last prompt for them.
  local key=$1$'\1'$COLUMNS$'\1'$_yamato_status$'\1'$options[promptpercent]
  key+=$options[promptbang]$options[promptsubst]$'\1'${(%):-%~}$'\1'${VIRTUAL_ENV-}
  local profile=${AWS_PROFILE-} region=${AWS_REGION:-${AWS_DEFAULT_REGION-}}
  local project=${CLOUDSDK_CORE_PROJECT:-${GOOGLE_CLOUD_PROJECT-}} subscription=${AZURE_SUBSCRIPTION_ID-}
  key+=$'\1'$_yamato_time$'\1'$OSTYPE$'\1'$profile$'\1'$region$'\1'$project$'\1'$subscription
  key+=$'\1'$_yamato_value[directory]$'\1'$_yamato_value[tools]$'\1'$_yamato_value[kubernetes]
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
    _yamato_format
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
