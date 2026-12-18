# yamato.zsh

zsh が最初にディレクトリと矢印を表示し、入力を受け付けます。
セッションごとに起動する Rust バックエンドから Git とツールチェーンの情報が届くと、入力中の文字とカーソル位置を保って 1 行目を更新します。

```text
yamato/src git:main [!?]                              rust v1.100.0
❯
```

## インストール

プラグインマネージャでこのリポジトリを読み込むと、`yamato.plugin.zsh` が読み込まれます。
初回は GitHub Release からバックエンドを裏でダウンロードし、終わるまではディレクトリと矢印だけを表示します。
ダウンロードが終わると、そのセッションのままバックエンドに接続します。

### sheldon

```toml
[plugins.yamato]
github = "kanaru0928/yamato.zsh"
```

### oh-my-zsh

```zsh
git clone https://github.com/kanaru0928/yamato.zsh "${ZSH_CUSTOM:-$HOME/.oh-my-zsh/custom}/plugins/yamato"
```

`.zshrc` で `ZSH_THEME=""` にし、`plugins` に `yamato` を加えます。

### 手動

```zsh
git clone https://github.com/kanaru0928/yamato.zsh ~/.yamato
echo 'source ~/.yamato/yamato.plugin.zsh' >> ~/.zshrc
```

### バックエンドの取得

[`assets.zsh`](assets.zsh) に、プラットフォームごとの版と SHA-256 を固定しています。
バックエンドは `${YAMATO_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/yamato}` に置き、SHA-256 が一致した場合だけ使います。
ダウンロードには `curl` か `wget`、検証には `sha256sum` か `shasum` を使います。
対応するのは macOS（arm64、x86_64）と Linux（x86_64、aarch64）です。
`assets.zsh` に該当する行がない場合は、`PATH` 上の `yamato` を起動します。
`YAMATO_BIN` を設定すると、ダウンロードせずにそのバックエンドを起動します。

### zcompile

`yamato.plugin.zsh` を `zcompile` しておくと、読み込みが速くなります。
`zcompile` は、同じディレクトリに `yamato.plugin.zsh.zwc` を作ります。
sheldon と oh-my-zsh には、プラグインを `zcompile` する機能がありません。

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

zsh は、`.zwc` が元のファイルより新しく、読み込む zsh と同じ版で作られている場合だけ `.zwc` を読みます。
それ以外の場合は元のファイルを読むので、プラグインや zsh を更新したら、もう一度 `zcompile` を実行してください。
sheldon のテンプレートを使う場合は、次の起動時に作り直されます。
`.zwc` より古い更新日時のまま元のファイルを置き換えると、中身が違っても `.zwc` が読まれます。
その場合は `.zwc` を削除するか作り直してください。

## 試し方

リポジトリのルートで次のコマンドを実行します。
起動した zsh でプラグインを読み込むと、そのセッションの `PROMPT` が切り替わります。

```zsh
cargo build --release
zsh -f
YAMATO_BIN=$PWD/target/release/yamato
source ./yamato.plugin.zsh
```

プラグインとバックエンドは同じ版を使ってください。
以前のダミー取得用の通信形式と `YAMATO_DUMMY_*` は使用しません。

## 表示項目と配置

設定ファイルは不要です。
次の既定値はプラグインを読み込む前に zsh で変更できます。
[設定ファイル](#設定ファイル) でも同じ設定を書けます。
配列内の順序が表示順になり、空配列でその位置の表示を省けます。

```zsh
YAMATO_LEFT=(dir git)
YAMATO_RIGHT=(tools)
YAMATO_INPUT=(arrow)
YAMATO_DIR_DEPTH=3
YAMATO_DIR_REPO=1
YAMATO_ADD_NEWLINE=1
```

- `dir` はホームを `~` で表し、末尾から指定した階層数を表示します。
  深さを `0` にすると省略しません。
  `git` が有効でリポジトリのルートが分かると、ルート名からのパスに切り替えます。
  この切り替えは `YAMATO_DIR_REPO=0` で無効にできます。
  書き込みできない場所には鍵の記号を付けます。
- `git` はブランチ名、または detached HEAD のコミット ID の先頭 7 桁を表示します。
  変更状態は下表の記号で示します。
- `tools` はプロジェクトに該当するツールのバージョンをまとめて表示します。
  `YAMATO_RIGHT=(node python rust venv)` のように個別に指定すると、指定したツールだけを調べます。
  `venv` は有効な Python 仮想環境の名前です。
- `arrow` は入力開始位置の `❯` です。
  `YAMATO_LEFT=()`、`YAMATO_RIGHT=()`、`YAMATO_INPUT=(dir git arrow)` で 1 行にできます。

| 記号 | Git の状態 |
| --- | --- |
| `⇡` / `⇣` / `⇕` | 上流に対して先行、遅延、分岐 |
| `$` / `=` | stash あり、競合あり |
| `✘` / `»` | 削除、リネーム |
| `!` / `+` / `?` | 未ステージの変更、ステージ済み、未追跡 |

右側は端末の表示幅に合わせ、右端に 1 桁の余裕を残します。
左右が重なる場合は右側を省き、それでも収まらない場合は左側の先頭を切り詰めます。
端末幅の変更は ZLE の再描画時に反映します。

プロンプトの先頭には、前の出力と区切る空行を入れます。
シェル起動直後や画面を消去した直後のプロンプトにも入れます。
`YAMATO_ADD_NEWLINE=0`、または設定ファイルの `add_newline = false` で空行を省けます。

## 見た目

表示項目ごとの書式を zsh のプロンプト書式で指定できます。
`%F{色}` や `%B` などの書式に加え、`$名前` の位置に表示値が入ります。
表示値は書式として解釈されず、そのまま表示されます。
既定値は次のとおりで、プラグインを読み込んだ後に変更しても次の描画から反映します。

```zsh
YAMATO_DIR_FORMAT='%B%F{cyan}$path%f%b$lock'
YAMATO_DIR_LOCK_FORMAT=$' %F{red}\ue0a2%f'
YAMATO_GIT_FORMAT='%B%F{magenta}git:$branch%f%b$status'
YAMATO_GIT_STATUS_FORMAT=' %B%F{red}[$flags]%f%b'
YAMATO_TOOL_FORMAT='%B%F{yellow}$name v$version%f%b'
YAMATO_VENV_FORMAT='%F{green}$name%f'
YAMATO_ARROW_FORMAT='%B%F{green}❯%f%b'
YAMATO_ARROW_ERROR_FORMAT='%B%F{red}❯%f%b'
YAMATO_SEPARATOR=' '
YAMATO_FILL=' '
YAMATO_FILL_FORMAT='$fill'
```

| 書式 | 使える値 |
| --- | --- |
| `YAMATO_DIR_FORMAT` | `$path` はディレクトリ、`$lock` は書き込みできない場合だけ `YAMATO_DIR_LOCK_FORMAT` を展開したもの |
| `YAMATO_GIT_FORMAT` | `$branch` はブランチ名、`$status` は変更がある場合だけ `YAMATO_GIT_STATUS_FORMAT` を展開したもの |
| `YAMATO_GIT_STATUS_FORMAT` | `$flags` は Git の状態の記号 |
| `YAMATO_TOOL_FORMAT` | `$name` はツールの識別名、`$version` はバージョン |
| `YAMATO_VENV_FORMAT` | `$name` は仮想環境の名前 |
| `YAMATO_ARROW_FORMAT` | 直前のコマンドが成功したときの矢印 |
| `YAMATO_ARROW_ERROR_FORMAT` | 直前のコマンドが失敗したときの矢印 |
| `YAMATO_FILL_FORMAT` | `$fill` は左右の間を埋める `YAMATO_FILL` の繰り返し |

`YAMATO_RUST_FORMAT` のように識別名を大文字にした変数を設定すると、そのツールだけ書式を変えられます。
Git の状態の記号は、プラグインを読み込む前に連想配列 `YAMATO_GIT_SYMBOLS` で置き換えられます。
指定しなかったキーには既定の記号が入ります。
キーは `ahead`、`behind`、`diverged`、`stash`、`conflict`、`deleted`、`renamed`、`modified`、`staged`、`untracked` です。
`YAMATO_SEPARATOR` は項目の間に入る文字列です。

```zsh
typeset -A YAMATO_GIT_SYMBOLS=(modified '*' untracked '…')
YAMATO_RUST_FORMAT=$'%F{red}\ue7a8 $version%f'
```

`YAMATO_FILL` は 1 行目の左右の間を埋める文字列です。
既定値は空白で、`YAMATO_FILL='─'` のように指定すると左右の間に線を引けます。
`YAMATO_FILL_FORMAT` の `$fill` 以外の部分を除いた幅を `YAMATO_FILL` の繰り返しで埋め、繰り返しに足りない残りは空白で埋めます。
右側を表示しない場合は線も引きません。
[設定ファイル](#設定ファイル) では、`fill` と `fill_format` を最上位のキーとして書きます。

```zsh
YAMATO_FILL='─'
YAMATO_FILL_FORMAT=' %F{8}$fill%f '
```

`prompt_percent` が無効な場合は、書式を取り除いた文字だけを表示します。

### Powerline

`YAMATO_DIR_BG` のように `YAMATO_<項目>_BG` で背景色を指定すると、その項目を Powerline 風のセグメントとして描きます。
ツールは `YAMATO_TOOL_BG` か、`YAMATO_RUST_BG` のようなツールごとの変数を使います。
左側と入力行では `YAMATO_LEFT_DIVIDER`（既定値 `$'\ue0b0'`）、右側では `YAMATO_RIGHT_DIVIDER`（既定値 `$'\ue0b2'`）を、隣の背景色との境目に描きます。
背景色を指定しない項目との間には `YAMATO_SEPARATOR` を入れます。
区切りの記号を表示するには Nerd Font などの Powerline 記号を含むフォントが必要です。

```zsh
YAMATO_DIR_FORMAT=' %F{black}$path%f '
YAMATO_DIR_BG=blue
YAMATO_GIT_FORMAT=$' %F{black}\ue0a0 $branch%f$status '
YAMATO_GIT_STATUS_FORMAT=' %F{black}$flags%f'
YAMATO_GIT_BG=green
YAMATO_TOOL_FORMAT=' %F{black}$name $version%f '
YAMATO_TOOL_BG=yellow
```

## 設定ファイル

zsh の変数の代わりに、TOML の設定ファイルを使えます。
次の順に探し、最初に見つかった 1 つだけを読みます。

1. `$HOME/yamato.toml`
2. `$HOME/.config/yamato/yamato.toml`

最上位のキーは `YAMATO_<キー>`、テーブル内のキーは `YAMATO_<テーブル>_<キー>` の変数になります。
`[git.symbols]` のような 2 段目のテーブルは、連想配列 `YAMATO_GIT_SYMBOLS` になります。
値には文字列、整数、真偽値、文字列の配列を使えます。
プラグインを読み込む前に設定した変数は、設定ファイルより優先します。

```toml
left = ["dir", "git"]
right = ["tools"]
separator = " "

[dir]
depth = 3
format = "%B%F{cyan}$path%f%b$lock"

[git.symbols]
modified = "*"

[rust]
format = "%F{red}\ue7a8 $version%f"
```

起動を遅らせないよう、zsh は TOML を読みません。
バックエンドが起動後に裏で設定ファイルを読み、zsh 用のスクリプト `${YAMATO_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/yamato}/config.zsh` に変換します。
zsh はプラグインの読み込み時にこのスクリプトを読みます。
設定ファイルを変更した後に起動したシェルでは、バックエンドがスクリプトを書き換えた次のプロンプトから反映します。
表示中のプロンプトは組み替えません。
ほかに開いているシェルには、次に起動したときから反映します。
プラグインの読み込み後に設定した変数も、設定ファイルより優先します。
設定ファイルを読めない場合は、前回のスクリプトを残します。
設定ファイルがなくなると、スクリプトを削除します。

### 既定の設定

次の内容は、設定ファイルがない場合の既定値と同じです。
変えたいキーだけを書けば、書かなかったキーには既定値が入ります。
背景色の `bg` と、`[rust]` の `format` のようなツールごとの書式には既定値がありません。
指定した場合だけ使います。

```toml
left = ["dir", "git"]
right = ["tools"]
input = ["arrow"]
add_newline = true
separator = " "
fill = " "
fill_format = "$fill"
left_divider = "\ue0b0"
right_divider = "\ue0b2"

[dir]
depth = 3
repo = true
format = "%B%F{cyan}$path%f%b$lock"
lock_format = " %F{red}\ue0a2%f"

[git]
format = "%B%F{magenta}git:$branch%f%b$status"
status_format = " %B%F{red}[$flags]%f%b"

[git.symbols]
ahead = "⇡"
behind = "⇣"
diverged = "⇕"
stash = "$"
conflict = "="
deleted = "✘"
renamed = "»"
modified = "!"
staged = "+"
untracked = "?"

[tool]
format = "%B%F{yellow}$name v$version%f%b"

[venv]
format = "%F{green}$name%f"

[arrow]
format = "%B%F{green}❯%f%b"
error_format = "%B%F{red}❯%f%b"
```

## 取得と再検証

ツールごとの識別名、判定ファイル、拡張子、実行コマンドは [ツール一覧](crates/yamato-core/src/catalog.rs) にあります。
たとえば `Cargo.toml` で Rust、`package.json` で Node.js、`pyproject.toml` で Python を検出します。
親を探索するときは Git ルートを含めてそこで止まり、親のホームディレクトリには入りません。
拡張子による判定は現在のディレクトリの先頭 5,000 エントリが対象です。

- ディレクトリと Git は 5 秒、ツールチェーンは 30 秒をキャッシュの有効期間とします。
  空 Enter では期限切れの項目だけを再取得し、実コマンドの終了後は両方を再検証します。
  同じ文脈で再取得に失敗した項目は前の値を使えます。
  期限切れの値を表示する前に最大 10ms だけ再検証の結果を待ち、間に合えば新しい値で表示します。
- `PWD`、`PATH`、`HOME`、`VIRTUAL_ENV`、`RUSTUP_TOOLCHAIN`、`PYENV_VERSION`、`JAVA_HOME`、`GOTOOLCHAIN`、`GIT_DIR`、`GIT_WORK_TREE`、`GIT_INDEX_FILE` または表示項目が変わると、前の文脈の結果を破棄します。
  それ以外の環境変数はバックエンド起動時の値を引き継ぎます。
- 送信中の要求は 1 件に限り、待機中は最新の文脈と実コマンドの世代だけを保持します。
  切断後は自動再接続せず、ローカルの項目と同じ文脈の表示値を使って入力を続けられます。
- 後続の `precmd` が `PROMPT` を置き換えた場合は、その表示を優先します。
  通常設定では元のプロンプトを囲む装飾を維持します。
  `prompt_percent` が無効で後続フックが表示を変更した場合、遅延表示を加えません。

### 外部コマンドを実行する範囲

Git やバージョン確認コマンドは、現在のディレクトリで、`PATH` 内の絶対パスのディレクトリから選んで実行します。
[Git の設定](https://git-scm.com/docs/git#_security) や [rustup のツールチェーン指定](https://rust-lang.github.io/rustup/overrides.html) などによって別のプログラムが起動する可能性があります。
信頼できない作業ツリーを扱う場合は、移動前に `YAMATO_LEFT=(dir)`、`YAMATO_RIGHT=()`、`YAMATO_INPUT=(arrow)` を設定すると、Git とツールチェーンのコマンドを実行せずに使えます。

## プラグインの生成

`yamato.plugin.zsh` は `plugin/*.zsh` から生成するので、直接は編集しません。
`plugin/*.zsh` を変更したら、次のコマンドで作り直してコミットします。

```sh
cargo xtask build-plugin
```

`cargo xtask` は、生成用の crate `crates/xtask` を実行する別名です（`.cargo/config.toml`）。
`cargo xtask build-plugin --check` と `cargo test` は、`yamato.plugin.zsh` が最新でなければ失敗します。

読み込み時に実行する処理は、入口の `plugin/yamato.zsh` にだけ置きます。
ほかのファイルはモジュールで、`plugin/yamato.zsh` の `# @modules` の位置に差し込みます。
モジュールには関数の定義と、そのモジュールが持つ状態の `typeset -g` だけを書きます。
並べる順番に意味はなく、ファイルを足すと自動で取り込みます。

| ファイル | 内容 |
| --- | --- |
| `plugin/yamato.zsh` | 入口: 読み込みの確認、設定の既定値、フックの登録 |
| `plugin/format.zsh` | 書式の展開 |
| `plugin/items.zsh` | 表示項目の値づくり |
| `plugin/join.zsh` | 項目の連結と Powerline |
| `plugin/layout.zsh` | 左右の配置と幅、プロンプトの使い回し |
| `plugin/hooks.zsh` | precmd などのフックと再描画 |
| `plugin/backend.zsh` | バックエンドとの通信 |
| `plugin/install.zsh` | バックエンドの取得と起動 |

`# @inline` を付けた関数は、生成時に呼び出し箇所へ中身を展開し、関数呼び出しの時間を省きます。
この関数は引数を取らず、呼び出し元の変数を読み書きします。
`local`、`return`、位置パラメータは使えません。

## テストとベンチマーク

`cargo test` は共通コアの単体テストと、対話 zsh の PTY テストを実行します。
ベンチマークは Git と rustc が使えるこのリポジトリ内で、ほかのテストと分けて実行します。

```sh
cargo test
cargo test --release --test prompt benchmark_prompt -- --ignored --nocapture
```

80 桁の PTY で zsh を 30 回起動し、各回の初回表示、最初のキーのエコー、Git と Rust がそろうまでの時間、空 Enter 100 回の合計時間を測ります。

設定ファイルによる起動時間の変化は、次のコマンドで測ります。

```sh
cargo test --release --test prompt benchmark_config -- --ignored --nocapture
```

設定ファイルがない場合と、変換済みの設定ファイルがある場合で、それぞれ zsh を 30 回起動して初回表示までの時間を比べます。

## リリース

`main` にマージしたコミットが Rust のコードや Cargo の設定、zsh スクリプトを変更していると、Release workflow が自動で実行されます。
GitHub の Actions 画面から `main` で手動実行することもできます。

1. 前回のタグ以降のコミットから、[git-cliff](https://git-cliff.org/) が次の版を決めます。
   `feat` はマイナー、破壊的変更はメジャー、それ以外はパッチを上げます。
   ただしメジャー版が 0 の間は、破壊的変更でもマイナーを上げます（[`cliff.toml`](cliff.toml)）。
2. 各プラットフォームのバックエンドをビルドします。
3. バックエンドの SHA-256 で [`assets.zsh`](assets.zsh) を更新し、`main` にコミットします。
4. そのコミットにタグを付けて Release を作り、バックエンドを添付します。

タグのコミットには、そのタグで配布するバックエンドの SHA-256 が入ります。
実行中に `main` が進んだ場合は、ステップ 3 の push が失敗し、リリースしません。
