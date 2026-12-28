# Deterministic peer for exercising the plugin without real command probes.
zmodload zsh/zselect zsh/system zsh/datetime
/bin/stty raw -echo
unsetopt multibyte
print ready

request() {
  local data='' chunk
  while sysread -s 4096 chunk; do
    data+=$chunk
    if [[ $data == *$'\0\0' ]]; then
      id=${data%% *}
      return 0
    fi
    print -r -- "+${#data}"
  done
  return 1
}

# Write the whole reply at once. zle runs fd handlers only when no key is
# pending, so a split reply lets the next key arrive before "done" is read.
reply() {
  local -i expires=$((EPOCHREALTIME * 1000 + YAMATO_DUMMY_TTL_MS))
  print -r -- "$id directory $expires"$'\t'"head=$1"$'\n'"$id tools $expires"$'\t'$'\n'"$id done"
}

dummy() {
  local -i count=0
  while request; do
    zselect -t $((YAMATO_DUMMY_DELAY_MS / 10))
    reply $((++count))
  done
}
