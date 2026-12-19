typeset -g _yamato_display _yamato_layout_key='' _yamato_layout_next=''
typeset -gi _yamato_columns=0
typeset -ga _yamato_tool_settings
typeset -g _yamato_tool_fields

# Freeze the time for redraws. zsh/datetime may not be loaded yet on
# the first prompt, in which case there is no second to cache against.
_yamato_clock() {
  local second=$EPOCHSECONDS clock='%D{%H:%M:%S}'
  local stamp="$second:${+TZ}:$TZ"
  if [[ -z $second || $stamp != "$_yamato_time_key" ]]; then
    _yamato_cached_time=${(%)clock}
    _yamato_time_key=$stamp
  fi
  _yamato_time=$_yamato_cached_time
}

# Tool-specific overrides are the only setting names determined at runtime.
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
  key+=$options[promptbang]$options[promptsubst]
  # Read live settings directly, including changes made by hooks/widgets.
  # Scanning and sorting every YAMATO_* parameter costs a pass per Enter.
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
    settings+=("$YAMATO_TOOL_FORMAT" "$YAMATO_TOOL_BG")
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
