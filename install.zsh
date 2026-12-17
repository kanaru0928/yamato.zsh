#!/bin/zsh -f
# Usage: install.zsh URL SHA256 FILE
# Downloads the backend to FILE once its SHA-256 matches, then prints "ok".
setopt err_exit

url=$1 sha=$2 file=$3
mkdir -p -- ${file:h}
tmp=$(mktemp "$file.XXXXXX")
trap 'rm -f -- "$tmp"' EXIT
if ((${+commands[curl]})); then
  curl -fsSL -o "$tmp" "$url"
elif ((${+commands[wget]})); then
  wget -qO "$tmp" "$url"
else
  exit 1
fi
if ((${+commands[sha256sum]})); then
  actual=$(sha256sum -b -- "$tmp")
elif ((${+commands[shasum]})); then
  actual=$(shasum -a 256 -b -- "$tmp")
else
  exit 1
fi
[[ ${actual%% *} == "$sha" ]]
chmod 755 "$tmp"
mv -f -- "$tmp" "$file"
print ok
