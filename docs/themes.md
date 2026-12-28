# 同梱のテーマ

どのテーマも、端末のフォントに Nerd Font を指定して使います。
テーマを選んだら、[設定手順](#設定手順) に進んでください。

## 端末の配色を使うテーマ

端末の色設定によって、スクリーンショットとは色が異なります。

### [powerline](../themes/powerline.toml)

![項目ごとに背景を色分けし、矢印でつないだプロンプト](themes/powerline.png)

### [nerdfont](../themes/nerdfont.toml)

![既定の配色にフォルダやブランチ、ツールのアイコンを加えたプロンプト](themes/nerdfont.png)

## 独自の配色を使うテーマ

次の 3 つのテーマは、24 ビットカラー対応の端末で使うと本来の色で表示されます。

### [catppuccin](../themes/catppuccin.toml)（Catppuccin Mocha）

![淡い青とラベンダー色を使った Catppuccin Mocha のプロンプト](themes/catppuccin.png)

### [tokyonight](../themes/tokyonight.toml)（Tokyo Night）

![青と紫に金色とオレンジを合わせた Tokyo Night のプロンプト](themes/tokyonight.png)

### [dracula](../themes/dracula.toml)

![紫と鮮やかなピンクを使った Dracula のプロンプト](themes/dracula.png)

## 設定手順

例として `dracula` を使います。
別のテーマを使う場合は、コマンドと設定ファイルの両方で `dracula` をテーマ名に置き換えてください。

まず、テーマファイルをダウンロードします。

```zsh
dir="${XDG_CONFIG_HOME:-$HOME/.config}/yamato/themes"
mkdir -p "$dir"
curl -fsSL -o "$dir/dracula.toml" \
  https://raw.githubusercontent.com/kanaru0928/yamato.zsh/main/themes/dracula.toml
```

次に、[設定ファイル](configuration.md#設定ファイル)（通常は `~/.config/yamato/yamato.toml`）の先頭にテーマ名を書きます。

```toml
theme = "dracula"
```

保存して新しい zsh を開き、Enter を押すとテーマを確認できます。
手元のファイルを直接指定する方法や、テーマの一部を変更する方法は [テーマの設定](configuration.md#テーマ) を参照してください。
