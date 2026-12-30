# 開発に参加する

不具合の報告や機能の提案は、Issue のテンプレートに沿って書いてください。
プロンプトの表示と取得の設計方針は [PROMPT_DESIGN.md](PROMPT_DESIGN.md) にあります。
新機能をどちらに実装するかは、[zsh と Rust の役割](PROMPT_DESIGN.md#zsh-と-rust-の役割) を参照してください。
作業の進め方とコミットの規約は [AGENTS.md](AGENTS.md) にあります。

## 開発中のバージョンを試す

リポジトリのルートで次のコマンドを実行します。
起動した zsh でプラグインを読み込むと、そのセッションの `PROMPT` が切り替わります。

```zsh
cargo build --release
zsh -f
YAMATO_BIN=$PWD/target/release/yamato
source ./yamato.plugin.zsh
```

プラグインとバックエンドは同じバージョンを使ってください。

## プラグインの生成

`yamato.plugin.zsh` は `plugin/*.zsh` から生成するので、直接は編集しません。
`plugin/*.zsh` を変更したら、次のコマンドで作り直してコミットします。

```sh
cargo xtask build-plugin
```

`cargo xtask` は、生成用の crate `crates/xtask` を実行する別名です（`.cargo/config.toml`）。
`cargo xtask build-plugin --check` と `cargo test` は、`yamato.plugin.zsh` が最新でなければ失敗します。

読み込み時に実行する処理はエントリポイントの `plugin/yamato.zsh` にだけ置きます。
ほかのファイルはモジュールで、`plugin/yamato.zsh` の `# @modules` の位置に差し込みます。
モジュールには関数の定義と、そのモジュールが持つ状態の `typeset -g` だけを書きます。
並べる順番に意味はなく、ファイルを足すと自動で取り込みます。

| ファイル | 内容 |
| --- | --- |
| `plugin/yamato.zsh` | エントリポイント: 読み込みの確認、フックの登録 |
| `plugin/config.zsh` | 設定ファイルの適用と既定値 |
| `plugin/format.zsh` | 書式の展開 |
| `plugin/items.zsh` | 表示項目の値づくり |
| `plugin/join.zsh` | 項目の連結と Powerline |
| `plugin/layout.zsh` | 左右の配置と幅、プロンプトの使い回し |
| `plugin/hooks.zsh` | precmd などのフックと再描画 |
| `plugin/backend.zsh` | バックエンドとの通信 |
| `plugin/install.zsh` | バックエンドの取得と起動 |
| `plugin/instant.zsh` | 起動ファイルの読み込み中の先行表示 |

`# @inline` を付けた関数は生成時に呼び出し箇所へ中身を展開し、関数呼び出しの時間を省きます。
この関数は引数を取らず、呼び出し元の変数を読み書きします。
`local`、`return`、位置パラメータは使えません。

## テストとベンチマーク

`cargo test` は共通コアの単体テストと、対話 zsh の PTY テストを実行します。

### PTY のスナップショット

対話 zsh に生成済みのプラグインを読み込み、80 桁での初回表示、入力中に Git と Rust の情報が届いた直後、30 桁に縮めた後の表示を確認します。
ディレクトリ名とバックエンドの応答はテスト用に固定しています。
色などの制御シーケンスを除き、空行と左右の間隔を含めて `tests/snapshots/prompt.txt` と比較します。

```sh
cargo test --test prompt prompt_screens -- --nocapture
```

意図した変更であれば、出力の `--- initial` から最後の入力行までを確認して期待値を更新し、同じコマンドで再確認します。

テストと画像生成は `crates/yamato-pty` で同じ PTY の操作と画面取得処理を共有します。
画像生成用の依存は `xtask` の `screenshot` feature で有効になります。
描画処理の単体テストは `cargo test -p xtask --features screenshot --bin screenshot` で実行します。

### PR やテーマ紹介用の画像

Linux と macOS で、同じ PTY の表示を PNG と SVG に保存できます。
次の例では、手元の等幅フォントと Catppuccin を使います。
同梱テーマには Nerd Font Mono を推奨します。

```sh
cargo xtask screenshot --theme catppuccin --font "/path/to/MyNerdFontMono-Regular.ttf"
```

`target/screenshots/catppuccin/` に初回の `initial`、入力中の `redraw`、幅を縮めた `narrow` をそれぞれ両形式で保存します。
PR には Git とツールの情報がそろった `redraw.png` が使えます。
SVG には字形をパスとして記録するため、閲覧側にはフォントが不要です。

- `--theme` には同梱テーマの名前か、作成中のテーマの TOML ファイルのパスを指定します。
  省略すると既定の配色で `target/screenshots/` に保存します。
- `--font` には TTF または OTF のファイルパスを指定します。
  必要な文字がないときは Unicode 番号を表示して停止します。
  フォントを用意しなくても、テーマ指定なしであれば等幅テキストの SVG を生成できます。
- `--tool` には [ツールの識別名](crates/yamato-core/src/catalog.rs) とバージョンを `node=22.14.0` の形式で指定します。
  省略時は `rust=1.82.0` を使います。
  複数回指定すると、指定したツールだけを引数の順に表示します。
  右側の表示が画面幅に収まらない場合は、通常のプロンプトと同様に非表示になります。

```sh
cargo xtask screenshot --theme dracula --tool node=22.14.0 --tool python=3.13.2
```

テーマとフォントは `YAMATO_SCREENSHOT_THEME` と `YAMATO_SCREENSHOT_FONT` でも指定でき、コマンドの引数が優先されます。
撮影する項目はディレクトリ、Git、ツール、入力矢印に固定しています。
撮影時の背景は `#000000`、前景は `#E5E5E5` です。
ANSI の 16 色と 256 色には [xterm](https://invisible-island.net/xterm/manpage/xterm.html) の既定パレットを使い、24 ビット色にはテーマの指定値をそのまま使います。
太字は字形の輪郭を太くして、Powerline の左右の三角形はセルに合わせて描画します。

#### 共通フォントを使う場合

次のスクリプトで [Nerd Fonts v3.5.1](https://github.com/ryanoasis/nerd-fonts/releases/tag/v3.5.1) の JetBrains Mono Nerd Font Mono を取得できます。
`gh`、`unzip`、`sha256sum` または `shasum` を使い、アーカイブの SHA-256 を照合してから `target/screenshot-font/` に展開します。
以降は `--font` と `YAMATO_SCREENSHOT_FONT` を省略するとこのフォントを使います。
通常のテストや画像生成ではフォントをダウンロードしません。

```sh
zsh tests/screenshot-font.zsh
for theme in themes/*.toml; do
  cargo xtask screenshot --theme "$theme" --tool node=22.14.0 --tool python=3.13.2
done
```

JetBrains Mono 本体は [SIL Open Font License 1.1](https://openfontlicense.org/ofl-faq/) で、収録アイコンには個別のライセンスがあります。
画像の公開時には展開先の `OFL.txt` と `README.md` の「Icon sets」を確認し、使用したアイコンの条件に応じてクレジットを添えてください。
たとえば `nerdfont` のフォルダー記号に使う [Font Awesome Free by Fonticons, Inc.](https://fontawesome.com/license/free) について、Nerd Fonts v3.5.1 の一覧には [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) と記載されています。
手元のフォントを使う場合も、画像の公開や字形のアウトライン化に関する利用条件を確認してください。

### ベンチマーク

ベンチマークは Git と rustc が使えるこのリポジトリ内で、ほかのテストと分けて実行します。

```sh
cargo test
cargo test --release --test prompt benchmark_prompt -- --ignored --nocapture
```

長い worktree 名で右側が省略されないよう、計測時はディレクトリの表示を `.` に固定します。
80 桁の PTY で zsh を 30 回起動し、各回の初回表示、最初のキーのエコー、Git と Rust がそろうまでの時間、空 Enter 100 回の合計時間を測ります。

設定ファイルによる起動時間の変化は、次のコマンドで測ります。

```sh
cargo test --release --test prompt benchmark_config -- --ignored --nocapture
```

設定ファイルがない場合と、変換済みの設定ファイルがある場合で、それぞれ zsh を 30 回起動して初回表示までの時間を比べます。

`plugin/**`、`*.zsh`、`*.rs` を変更すると、Benchmark workflow がこの 2 つのベンチマークを CI で実行します。
`main` への push では、[github-action-benchmark](https://github.com/benchmark-action/github-action-benchmark) が各項目の p50 と p95 を `gh-pages` ブランチの `dev/bench` に記録し、GitHub Pages のグラフで推移を見られます。
PR では、`main` の最新の記録と比べた比率を Job Summary に出します。
PR からは記録を更新せず、劣化しても CI は失敗しません。
共有のランナーで測るので計測値はぶれやすく、数倍の劣化を見つける程度の精度です。

## リリース

`main` にマージしたコミットが Rust のコードや Cargo の設定、zsh スクリプトを変更していると、Release workflow が自動で実行されます。
GitHub の Actions 画面から `main` で手動実行することもできます。

1. 前回のタグ以降のコミットから、[git-cliff](https://git-cliff.org/) が次のバージョンを決めます。
   `feat` はマイナー、破壊的変更はメジャー、それ以外はパッチを上げます。
   ただしメジャーバージョンが 0 の間は、破壊的変更でもマイナーを上げます（[`cliff.toml`](cliff.toml)）。
2. 各プラットフォームのバックエンドをビルドします。
3. バックエンドの SHA-256 で [`assets.zsh`](assets.zsh) を更新し、`main` にコミットします。
4. そのコミットにタグを付けて Release を作り、バックエンドを添付します。

タグのコミットにはそのタグで配布するバックエンドの SHA-256 が入ります。
実行中に `main` が進んだ場合は、ステップ 3 の push が失敗し、リリースしません。
