# 高速・軽量な zsh プロンプト — 設計・実装仕様

## 1. 背景と目的

zsh 向けに、Spaceship のように Git 情報や各種ツールチェーンのバージョンを表示する、オリジナルの高速・軽量なプロンプトを実装する。

最優先するのは、**コマンド実行終了からプロンプトの矢印が表示され、次の入力を開始できるまでの時間を最小化すること**。Git の大規模リポジトリや重いツールチェーン検出、バックエンドの応答遅延によって入力が止まってはならない。

単なる非同期実行ではなく、SWR (stale-while-revalidate) を採用して、Enter の連打で情報取得コマンドがキューに蓄積し、プロンプトが徐々に遅くなる問題を防ぐ。

本書では、ユーザーの要件と、議論に基づく推奨設計・暫定目標を区別する。具体的な実装方法は計測結果に基づき変更してよい。

## 2. 要件

### 必須

- zsh の対話シェル向けに実装する。
- ディレクトリ、終了ステータス、プロンプトの矢印など、即時に取得できる情報を先に描画する。
- Git 情報や各ツールチェーンのバージョンを lazy に取得・表示する。
- 有効な同一コンテキストのキャッシュがあれば、古い値も許容して即座に表示し、背後で再検証する。
- 情報取得の完了を待たず、ユーザーが次のコマンドを入力できるようにする。
- Enter 連打によって同一キーの取得ジョブを重複実行・蓄積させない。
- 入力中に情報が届いても、入力バッファやカーソル位置を維持する。
- 移動前のディレクトリや以前の実行環境の結果を、現在のプロンプトに誤って表示しない。
- バックエンドの不在、停止、遅延、情報取得失敗時もシェルの操作を妨げない。

### 推奨方針（実装時に検証・調整可能）

- Rust 製の常駐バックエンド + 薄い zsh プラグイン。
- ユーザー単位のシングルトンデーモン。
- Linux では systemd --user の socket activation、macOS では launchd LaunchAgent。
- デーモンはサービスマネージャーに依存しすぎず、自身でソケットを bind するモードも用意する。
- プロンプト表示のクリティカルパスでは、外部コマンド実行、fork/exec、ファイル探索、IPC の応答待ちをゼロにする。

## 3. 言語選択

**Rust を第一候補とする。**

- 常駐プロセスのメモリ消費やアロケーションを細かく管理できる。
- GC を持たないため、レイテンシのばらつきや長時間稼働時のメモリ特性を調査・制御しやすい。
- OS の低レベル API、Unix domain socket、ネイティブ Git ライブラリとの相性がよい。

Go も有力な選択肢。並行処理の実装や開発速度では Go に利点があり、常駐バックエンドであればランタイムの起動コストは毎回発生しない。Go の GC は大部分が並行実行されるため、GC だけを理由に Go を排除する必要はない。

言語差よりも、**情報取得処理をシェルの同期経路から隔離すること、適切なキャッシュとスケジューリングを行うこと**が性能にとって重要。Rust の優位性は未計測のため、仮説として扱う。

## 4. 全体アーキテクチャ

```mermaid
flowchart TB
    A["zsh #1: ローカル snapshot・描画"]
    B["zsh #2: ローカル snapshot・描画"]
    C["zsh #3: ローカル snapshot・描画"]
    S["Unix domain socket"]
    D["promptd: ユーザー単位のシングルトン"]
    E["共有 SWR cache / scheduler / singleflight"]
    F["Git provider"]
    G["Toolchain providers"]
    H["Other providers"]
    A <-->|非同期 IPC| S
    B <-->|非同期 IPC| S
    C <-->|非同期 IPC| S
    S <--> D
    D --> E
    E --> F
    E --> G
    E --> H
```

### zsh プラグイン

- 現在のセッションのコンテキスト管理。
- シェル内メモリに保持した snapshot だけを参照して描画。
- IPC を通してデーモンへ更新対象を通知。
- 応答を受けたら対応するセクションだけを更新し、適切なタイミングで ZLE を再描画。
- デーモン停止中は最小限のプロンプトまたは同一コンテキストのキャッシュにフォールバック。

### バックエンド（仮称 promptd）

- ローカル IPC サーバー。
- 複数クライアントのコンテキストと購読対象を管理。
- セクションごとの情報取得、キャッシュ、更新スケジューリング、重複排除。
- ワーカー数・外部プロセス数・キュー・キャッシュサイズの上限管理。
- 必要に応じてファイル変更を監視。
- 取得結果を、そのキーを必要とするクライアントに配信。

### 描画例（見た目は仮）

初回またはキャッシュミス時、すぐに表示する:

```text
~/projects/example
❯
```

バックグラウンド取得後、入力中の内容を維持して表示を更新する:

```text
~/projects/example  git:main +2  rust:1.89  node:22
❯ cargo build
```

表示形式や色、アイコンは設定可能にする方向。上記のバージョンは単なる表示例。

## 5. zsh 側の実装

標準機能を活用する。

| 機能 | 役割 |
| --- | --- |
| `precmd` | プロンプト表示前に終了ステータスを保存し、ローカル snapshot を適用 |
| `preexec` | 実際にコマンドが実行されることを記録する（空 Enter との区別） |
| `chpwd` | 作業ディレクトリの変更を検知 |
| `zle -F` | デーモンからの通知を FD 経由で受信 |
| `zle reset-prompt` | 現在の入力内容を保持してプロンプトを再展開 |
| `zsh/net/socket` | Unix domain socket へ接続するための標準モジュール |
| `zsh/system` | 必要に応じて FD の読み書きに利用 |
| `zshexit` | 接続の後処理 |

同期描画時の原則:

- 外部コマンド、コマンド置換、Git 探索、バージョン検出を行わない。
- `PROMPT` の展開そのものに外部コマンドを含めない。
- 即時に利用できるシェル変数と、取得済みの表示用 snapshot のみを用いる。
- デーモンの生存確認や再接続の完了を待たない。
- ZLE が起動している場合のみ必要な再描画を行う。ZLE 不在時の更新は次回表示へ反映する。
- IPC 結果をそのまま eval しない。ブランチ名等の制御文字、改行、zsh のプロンプト展開記号を適切にエスケープする。

接続部分の概念例（完成したプラグインではない）:

```zsh
zmodload zsh/net/socket
zsocket "$XDG_RUNTIME_DIR/promptd.sock"
typeset -g PROMPTD_FD=$REPLY
zle -F "$PROMPTD_FD" _promptd_on_response
```

**注意:** `zsocket` による接続や通常の FD 書き込みは、これだけで非ブロッキングになるわけではない。接続 backlog が満杯の場合や pipe/socket が満杯の場合にも描画経路を停止させない設計を検証する。

完全な非ブロッキング IPC を純粋な zsh の標準機能で保証できない場合は、シェルごとに小さな非同期ブリッジを一度だけ起動する方式、あるいはネイティブ zsh モジュールを検討してよい。プロンプトごとの外部プロセス生成は避ける。FD の EOF・切断エラーは監視を解除し、再接続はバックオフ付きで行う。

## 6. SWR / singleflight / coalescing

### キャッシュの状態

```rust
struct CacheEntry<T> {
    value: Option<T>,
    updated_at: Option<Instant>,
    refreshing: bool,
    dirty: bool,
}
```

これは概念的な構造体。実装ではキー、失敗時刻、世代、購読情報なども適宜管理する。

### 取得要求を受けたとき

1. fresh なキャッシュがあれば、取得済みの値を利用する。
2. stale なキャッシュがあれば、古い値をすぐに利用しつつ再検証を開始する。
3. キャッシュがなければ、そのセクションは最初は非表示とし、非同期で取得する。
4. 同一キーの取得が進行中なら、新たなジョブを追加せず進行中の取得を共有する。
5. 更新中に実際の変更が判明したときだけ dirty とし、必要なら完了後に最大1回の追加更新を行う。
6. 失敗時は、許容期限内の既存キャッシュがあれば維持する。必要に応じて最終値を非表示にし、再試行をバックオフする。

### Enter 連打への対策

単にバックグラウンドジョブを FIFO キューで処理すると、同じ情報を繰り返し取得するため負荷が蓄積する。以下を組み合わせる。

- **Singleflight:** 同一セクション・同一キャッシュキーについて同時に実行する取得は最大1つ。
- **Coalescing:** 重複する更新要求を1件に集約。待機中のコンテキスト変更は最新の要求を優先。
- **Backpressure:** 全体のワーカー数、外部プロセス数、ジョブキュー、送受信バッファに上限を設ける。
- **Invalidation:** ディレクトリ変更、実際のコマンド実行による変更、ファイル変更、TTL などを区別する。
- 空 Enter は実際の変更ではない。単なる再検証問い合わせで dirty フラグを立てない。
- 遅い取得を Enter ごとにキャンセル・再開して、逆に処理が完了しなくなる構造を避ける。
- タイムアウトした外部プロセスは回収し、必要に応じて子孫プロセスも停止できるようにする。

### コンテキストと世代管理

```text
request  : { generation: 42, cwd: "/project/a" }
request  : { generation: 43, cwd: "/project/b" }
response : { generation: 42, ... } -> 現在の描画には使わない
response : { generation: 43, ... } -> 描画に反映
```

generation はクライアント単位。Enter ごとではなく、cwd や関連する実行環境などが変化したときに進める。同じ generation 内でも、結果の順序逆転が起きないよう更新シーケンスを管理する。

古いコンテキストの結果も、対応する正しいキャッシュキーに保存すること自体は可能。異なるキーの stale 値を現在のプロンプトへ流用してはいけない。

## 7. セクションごとのキャッシュ戦略

| セクション | 主な更新契機 | キャッシュキーの候補 |
| --- | --- | --- |
| カレントディレクトリ | chpwd | シェル内情報 |
| 終了ステータス | コマンド終了 | シェル内情報 |
| Git branch | HEAD の変更、TTL | worktree |
| Git status | 実際のコマンド実行後、ファイル変更、TTL | worktree + 必要な設定 |
| Node.js | PATH、バージョンファイル、設定変更 | 実行ファイルの解決結果 + 関連環境 |
| Rust | toolchain 設定、PATH の変更 | 実行環境 + 有効な toolchain 設定 |
| Python | venv、PATH、バージョン設定の変更 | 実行環境 |
| Go | PATH、Go の設定変更 | 実行環境 |

TTL はセクション個別に設定し、変更頻度や取得コストに合わせる。同じユーザーの別ターミナルが同じ対象を参照していれば、可能な限り取得結果を共有する。

### Git provider

MVP では Git CLI を使い、必要な範囲の情報を取得する。

```sh
git --no-optional-locks status --porcelain=v2 --branch
```

- 作業ディレクトリを指定して実行し、branch、staged/unstaged/untracked、必要に応じて ahead/behind などを解釈する。
- 非 Git ディレクトリの検出結果もキャッシュする。
- 大きな worktree では untracked の走査が重くなるため、表示項目を設定できるようにする。
- `--no-optional-locks` を使い、バックグラウンド処理による不要なロック競合を抑える。
- Git の worktree やサブモジュールの扱いに注意し、単純な共通 .git ディレクトリだけで status のキーを決定しない。
- 必要に応じて TTL、ファイル監視、Git 自身のキャッシュを利用する。ユーザーの Git 設定は勝手に変更しない。
- さらに最適化が必要なら gix 等のネイティブライブラリ導入を検討する。

### Toolchain provider

- Node.js、Rust、Go、Python などのバージョンを取得する。
- 毎回 `node --version` や `rustc --version` を実行する設計は避ける。
- mise、asdf、rustup、venv などにより cwd と環境が異なる場合もある。
- デーモンの PATH を無条件に使ってはならない。クライアントの実際の解決環境を反映する。
- バージョン管理ツールにより、シェル関数や shim を使う場合の扱いは provider ごとに検証する。
- ツールが存在しない、失敗した、またはタイムアウトした場合はプロンプトに悪影響を与えない。
- プロンプト情報取得だけのためにネットワーク通信やツールの自動インストールを行わない。

## 8. IPC プロトコル

Unix domain socket を用いて、接続をセッション中は維持する。ソケットパスの候補は `$XDG_RUNTIME_DIR/promptd.sock`。

MVP の通信形式は JSON 等の単純な機械可読形式から始めてよい。ストリーム通信にはフレーミングが必要なので、最大長付きの改行区切りまたは長さプレフィックスなどを定義し、部分読み書きを処理する。

必要なデータの例:

```text
Client -> Daemon:
  Hello { protocol_version, client_id }
  Context { generation, cwd, relevant_env, enabled_sections }
  Refresh { generation, reason }

Daemon -> Client:
  Snapshot { generation, sequence, sections }
```

完全な実装形式ではなく、責務を示す例。

- 各クライアントに最終的に必要な snapshot を送る。古い中間状態を大量に溜めない。
- 送信先が読み取らない場合にデーモン全体がブロックしないようにする。
- 必要な環境変数のみ送信する。環境変数全体、認証情報、秘密情報は不用意に転送・保存・ログ出力しない。
- クライアントの cwd、環境、コンフィグを区別する。デーモン側のカレントディレクトリやグローバル環境をクライアントごとに書き換えず、各ジョブに明示的に渡す。
- IPC の入出力、メッセージ長、取得結果サイズを制限する。
- ソケットは所有ユーザーのみアクセス可能にし、IPC から任意コマンドを受け付けない。
- プロトコルバージョンを持ち、互換性がない場合は安全にフォールバックする。

## 9. デーモンのプロセス管理

### Linux: systemd --user + socket activation（推奨）

ユーザー単位でシングルトンとし、同一ユーザーの全シェルからキャッシュを共有する。root で動作させる必要はない。

`~/.config/systemd/user/promptd.socket`:

```ini
[Unit]
Description=Prompt daemon socket

[Socket]
ListenStream=%t/promptd.sock
SocketMode=0600
Accept=no

[Install]
WantedBy=sockets.target
```

`~/.config/systemd/user/promptd.service`:

```ini
[Unit]
Description=Prompt daemon

[Service]
Type=simple
ExecStart=%h/.local/bin/promptd daemon
Restart=on-failure
```

導入例:

```sh
systemctl --user daemon-reload
systemctl --user enable --now promptd.socket
```

- `Accept=no` によって、1つのサービスが複数クライアントの接続を受け付ける。
- デーモンは systemd から受け取る listening FD（LISTEN_PID/LISTEN_FDS または対応 API）を検証し、利用する。systemd が作成したソケットを自ら bind/unlink しない。
- systemd にサービス起動、多重起動防止、クラッシュ時の再起動、ソケットとログの管理を任せる。
- 初回接続時にデーモンが冷起動しても、zsh は応答を待たず描画する。
- 暫定案として、クライアントが0になってから5分間アイドルなら正常終了し、次回接続時に socket activation で復帰させる。アイドル時間は設定可能とする方向。
- アイドル時のキャッシュ破棄と、常駐によるメモリ消費のトレードオフは測定して調整する。

### systemd がない環境

- macOS: launchd のユーザー単位 LaunchAgent。
- WSL / Linux: systemd が利用できない場合は、ユーザー単位の自動起動。
- その他の Unix 系: ユーザー専用ディレクトリ、排他的ロックによる多重起動防止、自前のソケット bind/accept。
- 古いソケットの掃除と起動競合を安全に扱い、所有権確認なしの unlink や共有ディレクトリでの危険な作成を避ける。

サービスマネージャーによる起動差分をバックエンドのコアロジックから分離する。MVP は Linux を先行させてもよい。

## 10. Rust の実装構成案

まずは必要最低限の依存から始める。

| 候補 | 役割 |
| --- | --- |
| std | スレッド、プロセス管理、キャッシュ、Unix socket |
| crossbeam-channel | 有界チャネル、ワーカーとの通信 |
| rustix | FD や Unix の低レベル API |
| serde / serde_json | 設定・IPC |
| notify | ファイル監視（後から追加） |
| gix | ネイティブ Git 処理（後から追加） |

シンプルなイベントループと固定上限のワーカープールを第一候補とする。Tokio などの非同期ランタイムは必須ではないが、接続管理の簡潔さや性能が改善するなら採用してよい。

責務分離の一案:

```text
src/
  main.rs
  daemon/
    server.rs
    session.rs
    activation.rs
  ipc/
    protocol.rs
    transport.rs
  cache/
    store.rs
    scheduler.rs
  providers/
    git.rs
    toolchain.rs
    mod.rs
  config.rs
zsh/
  prompt.plugin.zsh
contrib/
  systemd/
    promptd.socket
    promptd.service
tests/
benches/
```

実際の名称、ディレクトリ構造、クレート選定は実装エージェントに委ねる。

## 11. 性能目標と計測

以下は実測値ではなく、暫定的な設計目標。

| 指標 | 目標 |
| --- | --- |
| プロンプト同期描画処理 | 1 ms 未満を目指す |
| Enter 連打時の描画レイテンシ | ほぼ一定、継続的な悪化がない |
| 描画のクリティカルパスでの外部コマンド | 0 回 |
| 描画のクリティカルパスでの IPC 応答待ち | 0 回 |
| 同一キーの同時実行ジョブ | 最大1個 |
| 取得失敗・デーモン停止時 | シェル操作を継続可能 |

プロンプトの表示速度は zsh やターミナル側の負荷にも影響を受ける。1 ms は絶対的な保証ではなく、実環境を明記した目標とする。

### ベンチマーク

PTY を用いて Enter 送信からプロンプトの矢印が出力されるまでの時間を計測する。必要に応じて実際に次の入力が可能となるまでの時間も別計測する。

- p50 / p95 / p99（可能なら p99.9）
- キャッシュなし初回、warm cache、stale cache を区別
- 小・大規模 Git リポジトリ、非 Git ディレクトリ
- 人為的に遅延する provider / 障害を起こす provider
- 連続 Enter 入力と長時間稼働
- 複数 zsh クライアントからの同時要求
- デーモン冷起動、クラッシュ、再起動
- デーモンの RSS、CPU 使用率、ワーカー数、外部コマンド実行数、キュー長
- 最小限の素の zsh プロンプトをベースラインにしてオーバーヘッドを評価

## 12. 実装順序と受け入れ基準

### Phase 1: 描画と非同期更新の最小構成

- 最小限の静的 zsh プロンプトを用意する。
- ダミー provider（遅延を任意に指定可能）と Rust デーモンを用意する。
- Unix domain socket 経由で非同期更新を受信する。
- 入力中のバッファとカーソルを保持して lazy rendering する。

受け入れ基準: provider が数秒かかっても、矢印の表示と入力開始を妨げない。

### Phase 2: SWR とスケジューリング

- 同一コンテキストのキャッシュ表示と再検証。
- singleflight、coalescing、ワーカーとキューの有界化。
- generation チェック、エラー時のバックオフ、タイムアウト。

受け入れ基準: 例えば 1,000 回の空 Enter を送っても、同一キーの同時取得数は1を超えず、要求数に比例してジョブキューが増えない。遅い結果が別プロジェクトの表示に混入しない。

### Phase 3: 実際の情報取得

- Git CLI provider。
- Node.js、Rust 等から段階的に toolchain provider を追加。
- セクション別のキャッシュキー、TTL、環境差分を検証。

受け入れ基準: 同一ユーザーの異なるターミナル間で共有可能なキャッシュを再利用しつつ、異なるバージョン管理環境の情報を混同しない。

### Phase 4: サービス管理と障害対策

- systemd --user による singleton / socket activation。
- 切断時のフォールバックと再接続。
- アイドル終了、メモリ上限、ログ管理。
- 他環境用の起動方式は必要に応じて追加。

受け入れ基準: デーモン停止中、ソケット切断時、バックエンドの応答停滞時も zsh でコマンド入力・実行が可能。空 Enter 連打で再接続ジョブを増殖させない。

### Phase 5: 計測と最適化

- PTY ベンチマークでレイテンシ分布を計測。
- 不要な外部プロセス、同期 I/O、アロケーション、再描画を調査。
- 結果に基づきファイル監視や Git ネイティブ処理などを追加。

### MVP では後回しにするもの

- 全ツールチェーンへの対応。
- 高度な Git ネイティブ実装。
- 複雑なテーマエンジン・設定 DSL。
- 常時ファイル監視やディスク永続キャッシュ（計測で必要となってから）。
- 完全な全 OS 対応。

## 13. 参照資料

- zsh hooks: https://zsh.sourceforge.io/Doc/Release/Functions.html
- zsh Line Editor: https://zsh.sourceforge.io/Doc/Release/Zsh-Line-Editor.html
- zsh modules: https://zsh.sourceforge.io/Doc/Release/Zsh-Modules.html
- systemd socket activation: https://www.freedesktop.org/software/systemd/man/latest/systemd.socket.html
- Git status: https://git-scm.com/docs/git-status
- Powerlevel10k gitstatus（常駐プロセスと通信の参考）: https://github.com/romkatv/powerlevel10k/tree/master/gitstatus
- Go GC: https://go.dev/doc/gc-guide
- Rust ownership: https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html

---

**設計の核:** プロンプトの描画はシェル内の snapshot だけで完結させる。重い処理はユーザー単位のデーモンに分離し、SWR・singleflight・coalescing・backpressure で制御する。最初に非同期境界とスケジューリングを完成させ、その後 provider や見た目を拡張する。
