#!/bin/zsh -f
# Usage: build-plugin.zsh [--check]
# Writes yamato.plugin.zsh by joining the files in plugin/ in the order below. A function
# marked with "# @inline" on the line above it is removed with its comment,
# and each line that only calls it is replaced by its body. With --check, fails instead of
# writing when yamato.plugin.zsh is out of date.
setopt err_exit extended_glob

root=${0:A:h:h}
out=$root/yamato.plugin.zsh
typeset -A bodies
typeset -a lines origins keep result
typeset -i n
files=(config layout prompt backend register)
for file in $root/plugin/*.zsh(N); do
  if ((! ${files[(Ie)${file:t:r}]})); then
    print -u2 "plugin/${file:t} is not listed in scripts/build-plugin.zsh"
    exit 1
  fi
done
for file in $root/plugin/$^files.zsh; do
  if (($#lines)); then
    lines+=('')
    origins+=('')
  fi
  n=0
  while IFS= read -r line; do
    lines+=("$line")
    origins+=("plugin/${file:t}:$((++n))")
  done <$file
done
typeset -i i j start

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
