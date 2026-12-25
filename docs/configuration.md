# 設定

設定ファイルは不要です。
既定の表示を変えたい場合に、TOML の設定ファイルを使います。

- [設定ファイル](#設定ファイル)
- [テーマ](#テーマ)
- [表示項目と配置](#表示項目と配置)
- [書式](#書式)
- [Git の状態の記号](#git-の状態の記号)
- [区切りと埋め文字](#区切りと埋め文字)
- [Powerline](#powerline)
- [起動中の先行表示](#起動中の先行表示)
- [既定の設定](#既定の設定)
- [zsh の変数で設定する](#zsh-の変数で設定する)

## 設定ファイル

次の順に探し、最初に見つかった 1 つだけを読みます。

1. `$HOME/yamato.toml`
2. `${XDG_CONFIG_HOME:-$HOME/.config}/yamato/yamato.toml`

`XDG_CONFIG_HOME` が空か相対パスの場合は `$HOME/.config` を使います。
バックエンドは環境変数を読むので、`XDG_CONFIG_HOME` は `export` しておきます。

変えたいキーだけを書けば、書かなかったキーには既定値が入ります。
値には文字列、整数、真偽値、文字列の配列を使えます。
キーには英小文字、数字、`_` を使えます。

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

### 反映のタイミング

起動を遅らせないよう、zsh は TOML を読みません。
バックエンドが起動後に裏で設定ファイルを読み、zsh 用のスクリプト `${YAMATO_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/yamato}/config.zsh` に変換します。
zsh はプラグインの読み込み時にこのスクリプトを読みます。

設定ファイルを変更した後に起動したシェルでは、バックエンドがスクリプトを書き換えた次のプロンプトから反映します。
表示中のプロンプトは組み替えません。
ほかに開いているシェルには次に起動したときから反映します。
設定ファイルを読めない場合は、前回のスクリプトを残します。
設定ファイルがなくなると、スクリプトを削除します。

## テーマ

見た目の設定を別の TOML ファイルにまとめ、テーマとして読み込めます。
設定ファイルの最上位に `theme` を書くと、そのファイルを読みます。

```toml
theme = "powerline"
```

- `/` を含まない名前は `${XDG_CONFIG_HOME:-$HOME/.config}/yamato/themes/<名前>.toml` を読みます。
- `/` を含む場合はファイルのパスとして扱います。
  相対パスは設定ファイルのあるディレクトリから、`~/` で始まるパスはホームから探します。

テーマファイルには設定ファイルと同じキーを書けます。
設定ファイルに書いたキーはテーマより優先し、テーブルはキーごとに重ねます。
次の例では、`[dir]` の `format` だけを設定ファイルの値に置き換え、テーマの `bg` はそのまま使います。

```toml
# ~/.config/yamato/themes/powerline.toml
[dir]
format = " %F{black}$path%f "
bg = "blue"
```

```toml
# ~/.config/yamato/yamato.toml
theme = "powerline"

[dir]
format = " %F{black}$path%f$lock "
```

テーマファイルに書いた `theme` は無視します。
テーマファイルを読めない場合は、設定ファイルを読めない場合と同じく前回のスクリプトを残します。
テーマファイルの変更も、設定ファイルの変更と同じタイミングで反映します。

リポジトリに同梱したテーマは [同梱のテーマ](themes.md) にあります。

## 表示項目と配置

プロンプトは 1 行目の左側（`left`）と右側（`right`）、入力行（`input`）からなります。
配列内の順序が表示順になり、空配列でその位置の表示を省けます。

```toml
left = ["os", "dir", "git"]
right = ["tools", "aws", "gcloud", "azure", "kubernetes", "time"]
input = ["arrow"]
```

| 表示項目 | 内容 |
| --- | --- |
| `os` | OS 名（同梱テーマではロゴ） |
| `dir` | カレントディレクトリ |
| `time` | プロンプトを表示したときのローカル時刻（`HH:MM:SS`） |
| `aws` | AWS のプロファイルとリージョン |
| `gcloud` | Google Cloud のプロジェクト |
| `azure` | Azure のサブスクリプション ID |
| `kubernetes` | Kubernetes のコンテキストと、設定されている場合は名前空間 |
| `git` | ブランチ名と変更状態 |
| `tools` | プロジェクトに該当するツールのバージョン |
| `node`、`rust` など | 指定したツールのバージョン |
| `venv` | 有効な Python 仮想環境の名前 |
| `arrow` | 入力開始位置の `❯` |

- `dir` はホームを `~` で表し、末尾から `[dir]` の `depth` で指定した階層数を表示します。
  `depth = 0` にすると省略しません。
  `git` が有効でリポジトリのルートが分かると、ルート名からのパスに切り替えます。
  この切り替えは `[dir]` の `repo = false` で無効にできます。
  階層数やリポジトリのルートでパスの先頭を省いたときは、`[dir]` の `truncation_prefix` をパスの前に付けます。
  `truncation_prefix = ".../"` とすると `.../hoge/fuga/piyo` のように表示します。
  この文字列は書式として解釈せず、そのまま表示します。
  書き込みできない場所には `[ro]` を付けます。
- `git` はブランチ名、または detached HEAD のコミット ID の先頭 7 桁を表示します。
  変更状態は [Git の状態の記号](#git-の状態の記号) で示します。
- `tools` はプロジェクトに該当するツールのバージョンをまとめて表示します。
  `right = ["node", "python", "rust", "venv"]` のように個別に指定すると、指定したツールだけを調べます。
  ツールの識別名と判定方法は [ツール一覧](../crates/yamato-core/src/catalog.rs) にあります。

クラウドの項目はシェルの変数だけを参照し、値がない項目は省きます。
各 CLI の設定ファイルや認証情報は読みません。

- `aws` は `AWS_PROFILE` と `AWS_REGION` を使います。
  `AWS_REGION` が空なら `AWS_DEFAULT_REGION` を使います。
  両方の情報がある場合は `aws:dev (ap-northeast-1)`、片方だけなら `aws:dev` や `aws:ap-northeast-1` と表示します。
- `gcloud` は `CLOUDSDK_CORE_PROJECT`、空なら `GOOGLE_CLOUD_PROJECT` を使います。
- `azure` は `AZURE_SUBSCRIPTION_ID` を使います。

`kubernetes` を配置すると、バックエンドが `KUBECONFIG` のファイルを裏で読みます。
複数のパスは `:` で区切り、同じキーは先のファイルを優先します。
未設定または空なら `$HOME/.kube/config` を読みます。
`current-context` がなければ省き、名前空間があれば `k8s:dev (team)` のように表示します。
`kubectl` の実行やクラスターへの接続は行いません。
読み込みは通常ファイル 1 つにつき 4 MiB までです。

`time` は空 Enter を含め、新しいプロンプトごとに更新します。
入力中の再描画では時刻を保ちます。

次のように書くと 1 行にできます。

```toml
left = []
right = []
input = ["dir", "git", "arrow"]
```

右側は端末の表示幅に合わせ、右端に 1 桁の余裕を残します。
左右が重なる場合は右側を省き、それでも収まらない場合は左側の先頭を切り詰めます。
端末幅の変更は ZLE の再描画時に反映します。

プロンプトの先頭には前の出力と区切る空行を入れます。
シェル起動直後や画面を消去した直後のプロンプトにも入れます。
`add_newline = false` で空行を省けます。

## 書式

表示項目ごとの書式を zsh のプロンプト書式で指定できます。
`%F{色}` や `%B` などの書式に加え、`$名前` の位置に表示値が入ります。
表示値は書式として解釈されず、そのまま表示されます。

| テーブル | キー | 使える値 |
| --- | --- | --- |
| `[dir]` | `format` | `$path` はディレクトリ、`$lock` は書き込みできない場合だけ `lock_format` を展開したもの |
| `[dir]` | `lock_format` | 書き込みできない場所に付ける記号 |
| `[git]` | `format` | `$branch` はブランチ名、`$status` は変更がある場合だけ `status_format` を展開したもの |
| `[git]` | `status_format` | `$flags` は Git の状態の記号 |
| `[tool]` | `format` | `$name` はツールの識別名、`$version` はバージョン |
| `[os]` | `format` | `$name` は OS 名、`$symbol` は macOS または Linux の Nerd Font ロゴ（ほかの OS ではどちらも `OSTYPE`） |
| `[time]` | `format` | `$time` はローカル時刻 |
| `[aws]` | `format` | `$profile` はプロファイル、`$region` はリージョン、`$name` は両者をまとめた表示値 |
| `[gcloud]` | `format` | `$project` はプロジェクト |
| `[azure]` | `format` | `$subscription` はサブスクリプション ID |
| `[kubernetes]` | `format` | `$context` はコンテキスト名、`$namespace` は名前空間、`$name` は両者をまとめた表示値 |
| `[venv]` | `format` | `$name` は仮想環境の名前 |
| `[arrow]` | `format` | 直前のコマンドが成功したときの矢印 |
| `[arrow]` | `error_format` | 直前のコマンドが失敗したときの矢印 |

`[rust]` のようにツールの識別名をテーブル名にすると、そのツールだけ書式を変えられます。
識別名に大文字を含むツールでは、テーブル名を小文字で書きます（`R` は `[r]`）。

```toml
[rust]
format = "%F{red}\ue7a8 $version%f"
```

`prompt_percent` が無効な場合は、書式を取り除いた文字だけを表示します。

## Git の状態の記号

`[git.symbols]` で記号を置き換えられます。
指定しなかったキーには既定の記号が入ります。

| キー | 既定の記号 | Git の状態 |
| --- | --- | --- |
| `ahead` / `behind` / `diverged` | `⇡` / `⇣` / `⇕` | 上流に対して先行、遅延、分岐 |
| `stash` / `conflict` | `$` / `=` | stash あり、競合あり |
| `deleted` / `renamed` | `✘` / `»` | 削除、リネーム |
| `modified` / `staged` / `untracked` | `!` / `+` / `?` | 未ステージの変更、ステージ済み、未追跡 |

```toml
[git.symbols]
modified = "*"
untracked = "…"
```

## 区切りと埋め文字

`separator` は項目の間に入る文字列です。

`tools` は複数のツールを 1 項目として表示します。
ツール間の区切りは `[tool]` の `separator` で指定します。
既定は半角スペース 1 個で、空文字にすると区切りを省けます。
隣り合う書式の末尾と先頭に半角スペースがあれば、それぞれ 1 個ずつ取り除いてから区切りを入れます。
`right = ["node", "rust"]` のように個別に並べた場合は通常の項目間の区切りを使います。

```toml
[tool]
separator = " | "
```

`fill` は 1 行目の左右の間を埋める文字列です。
既定値は空白で、`fill = "─"` のように指定すると左右の間に線を引けます。
`fill_format` の `$fill` 以外の部分を除いた幅を `fill` の繰り返しで埋め、繰り返しに足りない残りは空白で埋めます。
右側を表示しない場合は線も引きません。

`fill` には表示する文字だけを書きます。
`fill` に書いた `%F{cyan}` などの `%` エスケープは展開されず、そのままの文字列として並びます。
色などの装飾は、次の例のように `fill_format` で `$fill` を囲んで付けます。

```toml
fill = "─"
fill_format = " %F{8}$fill%f "
```

## Powerline

表示項目のテーブルに背景色 `bg` を指定すると、その項目を Powerline 風のセグメントとして描きます。
`tools` は全体で 1 つのセグメントになり、区切りを含めて `[tool]` の `bg` を使います。
`[rust]` などに `bg` を指定すると、そのツールだけ背景色を変更できます。
`[dir]` に背景色がある場合は `[os]`、`[tool]` に背景色がある場合は `[time]` の背景色が既定で白になります。
背景色を付けない場合は、該当項目に `bg = ""` を指定します。
背景色がある OS と時刻は、書式を省略すると Nerd Font のアイコンを使います。
背景色がなくても、ディレクトリの書式に同梱の `nerdfont` テーマのフォルダ記号（`\uf07b`）があれば OS ロゴを、OS の書式に `$symbol` があれば時計のアイコンを使います。
左側と入力行では `left_divider`（既定値 `"\ue0b0"`）、右側では `right_divider`（既定値 `"\ue0b2"`）を、隣の背景色との境目に描きます。
`left_divider` と `right_divider` は最上位のキーとして書きます。
背景色を指定しない項目との間には `separator` を入れます。
区切りの記号を表示するには Nerd Font などの Powerline 記号を含むフォントが必要です。

```toml
[dir]
format = " %F{black}$path%f "
bg = "blue"

[git]
format = " %F{black}\ue0a0 $branch%f$status "
status_format = " %F{black}$flags%f"
bg = "green"

[tool]
separator = " "
format = " %F{black}$name $version%f "
bg = "yellow"
```

## 起動中の先行表示

ZLE がプロンプトを描くのは、`.zshrc` などの起動ファイルをすべて読み終えた後です。
`instant = true` にすると、プラグインの読み込み時点でディレクトリと矢印を先に描き、残りの初期化を待つ間も表示します。
初期化が終わると、本来のプロンプトに置き換えます。
読み込み時にバックエンドも起動するので、最初のプロンプトから Git などの情報を表示できる場合があります。

```toml
instant = true
```

先行表示はプラグインを読み込んだ時点で描くので、それより前の処理は待ちます。
プラグインマネージャ経由で読み込むと、マネージャ自体の処理も待ちます。
効果を得るには、`.zshrc` の先頭でプラグインを読み込みます。
読み込み方は [インストール](installation.md#先行表示を使う場合) にあります。
有効にすると、次の点が変わります。

- 読み込みから最初のプロンプトまでの標準出力と標準エラー出力は一時ファイルに退避し、プロンプトの上にまとめて表示します。
  tmux の自動起動など端末への出力が必要なコマンドは、プラグインより前に置いてください。
  出力先が端末かどうかで動作を変えるコマンドは、端末ではないものとして動きます。
- 初期化中に入力した文字は矢印の後ろに表示され、本来のプロンプトに置き換わると編集できます。
  初期化中に Enter を押したり、入力が行を折り返したりすると、先に描いた表示が消え残ることがあります。
- 後続の初期化で `PATH` や仮想環境などが変わった場合、最初のプロンプトを描く前に新しい環境で要求し直し、最大 10ms だけ応答を待ちます。
  `PATH` だけが変わった場合は、有効期間内の Git の情報を再利用できます。
  間に合わなかった項目は、結果が届き次第表示します。
- `zsh -c` やスクリプトの実行、端末につながっていない場合は先行表示を描きません。

## 既定の設定

次の内容は、設定ファイルがない場合の既定値と同じです。
既定の表示は Nerd Font などの記号を含むフォントがなくても表示できます。
背景色の `bg` と、`[rust]` の `format` のようなツールごとの書式には既定値がありません。
指定した場合だけ使います。

```toml
left = ["os", "dir", "git"]
right = ["tools", "aws", "gcloud", "azure", "kubernetes", "time"]
input = ["arrow"]
add_newline = true
instant = false
separator = " "
fill = " "
fill_format = "$fill"
left_divider = "\ue0b0"
right_divider = "\ue0b2"

[dir]
depth = 3
repo = true
truncation_prefix = ""
format = "%B%F{cyan}$path%f%b$lock"
lock_format = " %F{red}[ro]%f"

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
separator = " "
format = "%B%F{yellow}$name v$version%f%b"

[os]
format = "%B%F{cyan}$name%f%b"

[time]
format = "%B%F{yellow}$time%f%b"

[aws]
format = "%F{yellow}aws:$name%f"

[gcloud]
format = "%F{blue}gcp:$project%f"

[azure]
format = "%F{cyan}azure:$subscription%f"

[kubernetes]
format = "%F{cyan}k8s:$name%f"

[venv]
format = "%F{green}$name%f"

[arrow]
format = "%B%F{green}❯%f%b"
error_format = "%B%F{red}❯%f%b"
```

## zsh の変数で設定する

設定ファイルの代わりに、`.zshrc` で zsh の変数を設定しても同じ設定ができます。
最上位のキーは `YAMATO_<キー>`、テーブル内のキーは `YAMATO_<テーブル>_<キー>` の変数になります。
`[git.symbols]` は連想配列 `YAMATO_GIT_SYMBOLS` になります。
変数は設定ファイルより優先します。
`theme` だけは zsh の変数で指定できず、設定ファイルにだけ書けます。

```zsh
YAMATO_RIGHT=(node python rust venv)
YAMATO_DIR_DEPTH=2
typeset -A YAMATO_GIT_SYMBOLS=(modified '*')
source ~/.yamato/yamato.plugin.zsh
```

書式の変数をプラグインの読み込み後に変更した場合も、次の描画から反映します。
