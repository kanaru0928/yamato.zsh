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
