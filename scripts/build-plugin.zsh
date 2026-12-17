#!/bin/zsh -f
# Usage: build-plugin.zsh [--check]
# Writes yamato.plugin.zsh from plugin/yamato.zsh, putting the other files in
# plugin/ where it says "# @modules". Modules only define functions and
# global state, so their order does not matter. A function marked with
# "# @inline" on the line above it is removed with its comment, and each line
# that only calls it is replaced by its body. With --check, fails instead of
# writing when yamato.plugin.zsh is out of date.
setopt err_exit extended_glob

root=${0:A:h:h}
out=$root/yamato.plugin.zsh
typeset -A bodies
typeset -a lines origins keep result

# Appends a file to lines, recording where each line came from.
read_file() {
  local line
  local -i n=0
  while IFS= read -r line; do
    lines+=("$line")
    origins+=("plugin/${1:t}:$((++n))")
  done <$1
}

# Fails unless lines from FIRST on are only comments, function definitions
# and typeset -g, which may continue up to a line with a closing parenthesis.
check_module() {
  local -i k
  for ((k = $1; k <= $#lines; k++)); do
    case $lines[k] in
      '' | '#'* | 'typeset -g'*[^\(]) ;;
      'typeset -g'*'(')
        while [[ $lines[k] != ')' ]]; do ((++k)); done
        ;;
      _[a-z_]##'() {')
        while [[ $lines[k] != '}' ]]; do ((++k)); done
        ;;
      *)
        print -u2 "$origins[k]: modules only define functions and global state"
        exit 1
        ;;
    esac
  done
}

read_file $root/plugin/yamato.zsh
entry=("${lines[@]}") entry_origins=("${origins[@]}")
lines=() origins=()
for ((i = 1; i <= $#entry; i++)); do
  if [[ $entry[i] != '# @modules' ]]; then
    lines+=("$entry[i]")
    origins+=("$entry_origins[i]")
    continue
  fi
  for file in $root/plugin/*.zsh~*/yamato.zsh(N); do
    ((first = $#lines + 1))
    read_file $file
    check_module $first
    lines+=('')
    origins+=('')
  done
  lines[-1]=() origins[-1]=()
done
typeset -i i j start first

# Inlined bodies run in the caller, so they take input only from its
# variables and must not declare locals or leave early.
for ((i = 1; i <= $#lines; i++)); do
  [[ $lines[i] == '# @inline' ]] || continue
  if [[ ${lines[i+1]} != (#b)(_[a-z_]##)'() {' ]]; then
    print -u2 "$origins[i]: @inline must precede a function definition"
    exit 1
  fi
  name=$match[1] body=()
  for ((start = i; start > 1; start--)); do
    [[ ${lines[start-1]} == '#'* ]] || break
  done
  for ((j = i + 2; j <= $#lines; j++)); do
    [[ $lines[j] != '}' ]] || break
    if [[ $lines[j] == *(\$[0-9@*#]|\$\{[0-9@*#]|return|local|typeset|shift)* ]]; then
      print -u2 "$origins[j]: $name cannot be inlined: $lines[j]"
      exit 1
    fi
    body+=("${lines[j]#  }")
  done
  bodies[$name]=${(F)body}
  [[ -n ${lines[j+1]} ]] || ((j++))
  for (( ; start <= j; start++)); do keep[start]=0; done
done

result=('# Generated from plugin/*.zsh by scripts/build-plugin.zsh. Do not edit.')
for ((i = 1; i <= $#lines; i++)); do
  [[ $keep[i] != 0 ]] || continue
  if [[ $lines[i] == (#b)(' '#)(_[a-z_]##) && -n ${bodies[$match[2]]-} ]]; then
    for line in "${(@f)bodies[$match[2]]}"; do
      result+=("${line:+$match[1]$line}")
    done
  else
    result+=("$lines[i]")
  fi
done
for name in ${(k)bodies}; do
  if [[ ${(F)result} == *$name* ]]; then
    print -u2 "$name is used other than as a whole-line call"
    exit 1
  fi
done

if [[ $1 == --check ]]; then
  if [[ "$(<$out)" != ${(F)result} ]]; then
    print -u2 "yamato.plugin.zsh is out of date. Run make."
    exit 1
  fi
else
  print -r -- ${(F)result} >$out
fi
