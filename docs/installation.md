# インストール

プラグインマネージャごとの読み込み方は [README](../README.md#インストール) にあります。
ここでは、バックエンドの取得、先行表示を使う場合の読み込み位置、読み込みを速くする `zcompile` について説明します。

## バックエンドの取得

[`assets.zsh`](../assets.zsh) にプラットフォームごとのバージョンと SHA-256 を固定しています。
バックエンドは `${YAMATO_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/yamato}` に置き、SHA-256 が一致した場合だけ使います。
ダウンロードには `curl` か `wget`、検証には `sha256sum` か `shasum` を使います。
対応するのは macOS（arm64、x86_64）と Linux（x86_64、aarch64）です。

`assets.zsh` に該当する行がない場合は、`PATH` 上の `yamato` を起動します。
`YAMATO_BIN` を設定すると、ダウンロードせずにそのバックエンドを起動します。

```zsh
YAMATO_BIN=/path/to/yamato
source ~/.yamato/yamato.plugin.zsh
```

## 先行表示を使う場合

[先行表示](configuration.md#起動中の先行表示) は、プラグインを読み込んだ時点で描きます。
それより前にある処理を待つので、`.zshrc` の先頭で `yamato.plugin.zsh` を直接読み込みます。
プラグインマネージャ経由で読み込むと、マネージャ自体の処理を待ちます。

- sheldon の `eval "$(sheldon source)"` は、`sheldon` コマンドの実行が終わってから、`plugins.toml` に書いた順にプラグインを読み込みます。
- oh-my-zsh の `source $ZSH/oh-my-zsh.sh` は、`compinit` と `lib/*.zsh` を読み込んだ後にプラグインを読み込みます。

プラグインマネージャで入れたまま、そのファイルを `.zshrc` の先頭で読み込めます。
後からマネージャが読み込んでも、2 回目の読み込みは何もしません。
`instant = true` は設定ファイルに書くか、読み込みの前に `YAMATO_INSTANT=1` を設定します。

sheldon は、データディレクトリの `repos/github.com/kanaru0928/yamato.zsh` にリポジトリを置きます。
初回の `sheldon source` でリポジトリを取得するまではファイルがないため、あるときだけ読み込みます。

```zsh
# .zshrc の先頭
yamato=${SHELDON_DATA_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/sheldon}/repos/github.com/kanaru0928/yamato.zsh/yamato.plugin.zsh
[[ -r $yamato ]] && source $yamato
```

oh-my-zsh の場合です。

```zsh
# .zshrc の先頭
source "${ZSH_CUSTOM:-$HOME/.oh-my-zsh/custom}/plugins/yamato/yamato.plugin.zsh"
```

手動で入れた場合は、README の手順のように `.zshrc` の末尾へ追記するのではなく、先頭に書きます。

```zsh
# .zshrc の先頭
source ~/.yamato/yamato.plugin.zsh
```

## zcompile

`yamato.plugin.zsh` を `zcompile` しておくと、読み込みが速くなります。
`zcompile` は、同じディレクトリに `yamato.plugin.zsh.zwc` を作ります。
sheldon と oh-my-zsh にはプラグインを `zcompile` する機能がありません。

手動で入れた場合と oh-my-zsh の場合は、インストール先のファイルを指定して実行します。

```zsh
zcompile ~/.yamato/yamato.plugin.zsh
zcompile "${ZSH_CUSTOM:-$HOME/.oh-my-zsh/custom}/plugins/yamato/yamato.plugin.zsh"
```

sheldon では、`.zwc` が古いか無いときに `zcompile` するテンプレートを読み込みの前に適用します。

```toml
[templates]
zcompile = """
{% for file in files %}[[ "{{ file }}.zwc" -nt "{{ file }}" ]] || zcompile "{{ file }}"
{% endfor %}"""

[plugins.yamato]
github = "kanaru0928/yamato.zsh"
apply = ["zcompile", "source"]
```

zsh は、`.zwc` が元のファイルより新しく、読み込む zsh と同じバージョンで作られている場合だけ `.zwc` を読みます。
それ以外の場合は元のファイルを読むので、プラグインや zsh を更新したら、もう一度 `zcompile` を実行してください。
sheldon のテンプレートを使う場合は、次の起動時に作り直されます。
`.zwc` より古い更新日時のまま元のファイルを置き換えると、中身が違っても `.zwc` が読まれます。
その場合は `.zwc` を削除するか作り直してください。
