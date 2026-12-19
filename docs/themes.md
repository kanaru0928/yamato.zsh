# 同梱のテーマ

リポジトリの [`themes`](../themes) に、そのまま使えるテーマファイルを置いています。
テーマの読み込み方と、設定ファイルとの重なり方は [設定](configuration.md#テーマ) にあります。

| テーマ | 見た目 | 必要なもの |
| --- | --- | --- |
| [`powerline`](../themes/powerline.toml) | 端末の 16 色で描く Powerline 風のセグメント | Nerd Font |
| [`nerdfont`](../themes/nerdfont.toml) | 既定の配色に Nerd Font のアイコンを加えたもの | Nerd Font |
| [`catppuccin`](../themes/catppuccin.toml) | Catppuccin Mocha の配色の Powerline 風のセグメント | Nerd Font、24 bit 色 |
| [`tokyonight`](../themes/tokyonight.toml) | Tokyo Night（Night）の配色の Powerline 風のセグメント | Nerd Font、24 bit 色 |
| [`dracula`](../themes/dracula.toml) | Dracula の配色の Powerline 風のセグメント | Nerd Font、24 bit 色 |

## 使い方

テーマファイルを `${XDG_CONFIG_HOME:-$HOME/.config}/yamato/themes/` にコピーし、設定ファイルで名前を指定します。

```zsh
mkdir -p ~/.config/yamato/themes
curl -fsSL -o ~/.config/yamato/themes/dracula.toml \
  https://raw.githubusercontent.com/kanaru0928/yamato.zsh/main/themes/dracula.toml
```

```toml
# ~/.config/yamato/yamato.toml
theme = "dracula"
```

プラグインをリポジトリごと取得している場合は、コピーせずにパスで指定することもできます。

```toml
theme = "~/.yamato/themes/dracula.toml"
```

テーマの一部だけを変えたい場合は、変えたいキーを設定ファイルに書きます。

## 必要なもの

- Nerd Font：Powerline の区切り記号（`\ue0b0`、`\ue0b2`）や、ブランチ（`\ue0a0`）、鍵、フォルダ、ツールのアイコンを表示するのに使います。
- 24 bit 色：`catppuccin`、`tokyonight`、`dracula` は `%F{#rrggbb}` で色を指定します。
  24 bit 色に対応していない端末では、`.zshrc` で `zmodload zsh/nearcolor` を実行すると、近い 256 色で表示します。

## 各テーマの内容

どのテーマでも macOS と Linux では OS 名の代わりに Nerd Font のロゴを表示します。
文字に戻す場合は設定ファイルの `[os]` に `format = "$name"` を指定します。

### powerline

`dir`、`git`、`tool`、`venv` に背景色を付け、文字を黒で描きます。

| 表示項目 | 背景色 |
| --- | --- |
| `dir` | `blue` |
| `git` | `green` |
| `tool` | `yellow` |
| `venv` | `cyan` |

書き込みできない場所には `[ro]` の代わりに鍵のアイコンを付けます。

### nerdfont

既定の配色のまま、次のアイコンを加えます。
背景色は使いません。

| 表示項目 | アイコン |
| --- | --- |
| `dir` | フォルダ（`\uf07b`）。書き込みできない場所には鍵（`\uf023`） |
| `git` | ブランチ（`\ue0a0`） |
| `rust`、`node`、`python`、`go`、`ruby`、`java`、`php`、`swift` | 各言語のアイコン。名前の代わりに表示 |
| `venv` | Python のアイコン（`\ue73c`） |

ほかのツールは、既定と同じく名前とバージョンを表示します。

### catppuccin、tokyonight、dracula

`powerline` と同じ構成で、各配色の色を使います。
ツールは `nerdfont` と同じく、`rust`、`node`、`python`、`go`、`ruby`、`java`、`php`、`swift` の名前の代わりにアイコンを表示します。
セグメントの文字には各配色の背景色を使い、矢印は成功時に緑、失敗時に赤で描きます。

| 表示項目 | Catppuccin Mocha | Tokyo Night | Dracula |
| --- | --- | --- | --- |
| 文字 | `#1e1e2e`（Base） | `#1a1b26`（bg） | `#282a36`（Background） |
| `dir` の背景 | `#89b4fa`（Blue） | `#7aa2f7`（blue） | `#bd93f9`（Purple） |
| `git` の背景 | `#cba6f7`（Mauve） | `#bb9af7`（magenta） | `#ff79c6`（Pink） |
| `tool` の背景 | `#f9e2af`（Yellow） | `#e0af68`（yellow） | `#f1fa8c`（Yellow） |
| `venv` の背景 | `#a6e3a1`（Green） | `#9ece6a`（green） | `#50fa7b`（Green） |
| 成功時の矢印 | `#a6e3a1`（Green） | `#9ece6a`（green） | `#50fa7b`（Green） |
| 失敗時の矢印 | `#f38ba8`（Red） | `#f7768e`（red） | `#ff5555`（Red） |
