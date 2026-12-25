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
        _yamato_format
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
      _yamato_format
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
