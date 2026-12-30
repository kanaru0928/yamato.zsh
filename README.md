# yamato.zsh

シェルの起動と入力を待たせない、低遅延な zsh プロンプトです。
最初に OS 名やディレクトリ、時刻、矢印を表示して、すぐに入力を受け付けます。
Git、ツールチェーン、Kubernetes の情報は、セッションごとに起動する Rust バックエンドが裏で取得します。
情報が届くと、入力中の文字とカーソル位置を保ったまま 1 行目を更新します。

```text
macOS yamato/src git:main [!?]           rust v1.100.0 aws:dev 14:05:32
❯
```

## 特徴

- 起動直後やコマンドの終了直後から、取得を待たずに入力できます。
- Git のブランチと変更状態、プロジェクトで使うツールのバージョンを表示します。
- AWS、Google Cloud、Azure の環境変数や Kubernetes のコンテキストを表示します。
- 取得した情報をキャッシュし、空 Enter では期限切れの項目だけを取得し直します。
- 表示項目の並びと書式を TOML の設定ファイルで変えられます。
  Powerline 風の表示にもできます。
- 見た目の設定をテーマファイルにまとめて読み込めます。
- 既定の表示は Nerd Font がなくても崩れません。

## 動作環境

- zsh
- macOS（arm64、x86_64）または Linux（x86_64、aarch64）
- バックエンドのダウンロードに `curl` か `wget`、検証に `sha256sum` か `shasum`

ほかのプラットフォームでは `PATH` 上の `yamato` をバックエンドとして起動します。
詳しくは [インストール](docs/installation.md#バックエンドの取得) を参照してください。

## インストール

プラグインマネージャでこのリポジトリを読み込むと、`yamato.plugin.zsh` が読み込まれます。
初回は GitHub Release からバックエンドを裏でダウンロードし、終わるまではシェル内で分かる項目だけを表示します。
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

バックエンドの置き場所や、`zcompile` で読み込みを速くする方法は [インストール](docs/installation.md) にあります。
[先行表示](docs/configuration.md#起動中の先行表示) を使う場合の読み込み方も [インストール](docs/installation.md#先行表示を使う場合) にあります。

## 設定

設定ファイルは不要です。
変えたい場合は、`${XDG_CONFIG_HOME:-$HOME/.config}/yamato/yamato.toml` に変えたいキーだけを書きます。

```toml
# 1 行目の右側に表示するツールを絞る
right = ["node", "python", "rust", "venv"]

[dir]
# ディレクトリを末尾から 2 階層だけ表示する
depth = 2
# 先頭を省いたパスに .../ を付ける
truncation_prefix = ".../"

[git.symbols]
modified = "*"
```

設定できる項目と既定値は [設定](docs/configuration.md) にあります。

## 外部コマンドの実行について

Git の情報とツールのバージョンを得るため、バックエンドは現在のディレクトリで `git` などのコマンドを実行します。
リポジトリの設定によっては、別のプログラムが起動する可能性があります。
信頼できない作業ツリーを扱う場合は、[外部コマンドを実行する範囲](docs/how-it-works.md#外部コマンドを実行する範囲) を確認してください。

## ドキュメント

- [インストール](docs/installation.md): バックエンドの取得と `zcompile`
- [設定](docs/configuration.md): 設定ファイル、テーマ、表示項目、書式、既定値
- [同梱のテーマ](docs/themes.md): Powerline、Nerd Font、Catppuccin、Tokyo Night、Dracula のテーマ
- [仕組み](docs/how-it-works.md): 情報の取得と再検証、外部コマンドを実行する範囲
- [ベンチマーク](https://kanaru0928.github.io/yamato.zsh/dev/bench/): `main` での初回表示までの時間の推移
- [開発に参加する](CONTRIBUTING.md): ビルド、テスト、リリース

## テーマのスクリーンショットを更新する

[同梱のテーマ](docs/themes.md) に載せる画像は、共通フォントと `cargo xtask screenshot` を使って生成します。
たとえば `dracula` を更新する場合は、Git とツールの情報がそろった `redraw.png` を使います。

```zsh
zsh tests/screenshot-font.zsh
cargo xtask screenshot --theme dracula --tool node=22.14.0 --tool python=3.13.2
cp target/screenshots/dracula/redraw.png docs/themes/dracula.png
```

全テーマで Node.js 22.14.0 と Python 3.13.2 をこの順に表示します。
`--tool` の省略時は Rust 1.82.0 を表示します。
詳しい指定方法や全テーマをまとめて生成する手順は [開発ガイド](CONTRIBUTING.md#pr-やテーマ紹介用の画像) を参照してください。

## ライセンス

[MIT License](LICENSE)
