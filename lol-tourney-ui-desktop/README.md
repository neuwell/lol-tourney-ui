# lol-tourney-ui-desktop

League of Legends の試合ステータス（ゲーム時間、ドラゴンやバロンの湧きタイマーなど）を表示する、大会配信用のデスクトップアプリです。Tauri 2（Rust）と React で作っています。

- データの取得元: ゲームクライアントの Live Client Data API（`https://127.0.0.1:2999/liveclientdata`）
- LoL の API・データに関するリファレンス: [docs/lol-dev-reference.md](docs/lol-dev-reference.md)

## 構成

```
[LoL ゲームクライアント :2999]
        ↑ 1 秒ごとに取得（Rust の常駐タスク 1 つ）
[Rust: Tracker] ── 状態（ViewState）を保持
   ├─ Tauri イベント "state" ──→ Control Panel（Tauri window。取得の開始・停止、チーム名の入力）
   └─ ローカルサーバー :3939 ──→ Viewer（OBS のブラウザソース。表示専用）
        GET /           Viewer ページ
        GET /api/state  現在の状態（JSON）
        GET /ws         状態を WebSocket で配信（接続時と変化時）
```

- 状態を持っているのは Rust 側だけです。Viewer をリロードしたり、OBS を開き直したりしても、同じ状態が表示されます。
- サーバーは `127.0.0.1` だけで待ち受けます（同じ PC の OBS から読み込む前提）。ポートは環境変数 `VIEWER_PORT` で変更できます。

### OBS の設定

1. アプリを起動し、Control Panel に表示される Viewer URL をコピーします（本番ビルドでは `http://localhost:3939/`）。
2. OBS で「ソース → ブラウザ」を追加し、URL に貼り付けます。背景は透過されます。
3. Control Panel の Auto Switch を ON にすると、取得が始まります。

## セットアップ

```sh
yarn install
```

## 開発

```sh
yarn tauri dev        # ゲームを起動中の PC で、本物のゲームにつないで開発
```

### モックで開発（ゲームなし）

`mock/server.mjs` はシナリオ再生型のモックです。ゲーム時間が進み、時刻に達したイベントだけが `eventdata` に現れます。

```sh
yarn mock                                  # 0:00 から等倍で再生
MOCK_START=1450 MOCK_SPEED=10 yarn mock    # 24:10 から 10 倍速で再生
MOCK_SCENARIO=mock/scenarios/xxx.json yarn mock

# 別のターミナルで、アプリの接続先をモックに切り替えて起動
DEV_LOL_API_URL=http://localhost:3999/liveclientdata yarn tauri dev
```

開発モード（`yarn tauri dev`）の Viewer URL は `http://localhost:1420/viewer.html` です。Vite が `/ws` と `/api` をアプリのサーバーに中継し、`http://localhost:3939/` にアクセスした場合も Vite にリダイレクトします。

### 本物の試合を記録してシナリオにする

試合中（観戦・リプレイ中でも可）に実行します。1 秒ごとにファイルを上書き保存するので、Ctrl+C でいつ止めても記録は残ります。

```sh
yarn mock:record    # -> mock/scenarios/<timestamp>.json
```

### devcontainer から使う場合

`.devcontainer/` の docker-compose で、次の 3 つが起動します。

| サービス | 役割 |
|---|---|
| `rust-devcontainer` | 開発用コンテナ。リポジトリ全体を `/work` にマウントし、ルートをワークスペースとして開く |
| `mock` | `mock/server.mjs` を `:33000` で起動する。コンテナ内の `DEV_LOL_API_URL` は最初からここを向いている |
| `https-proxy` | ホストの `https://localhost:2999` を mock に中継する（ゲームの代わりにホスト側から試すため） |

- 初回だけ、ホストで `docker network create tennis-court` を実行しておく必要があります。
- アプリの画面は、noVNC（`http://localhost:6080`、パスワード `pass`）で見られます。
- 本物のゲームはホスト PC で動くので、コンテナ内の `127.0.0.1:2999` からは届きません。接続先をホストに向けてください。このとき、ホストの 2999 番ポートはゲームが使うため、`https-proxy` は止めておいてください。

  ```sh
  DEV_LOL_API_URL=https://host.docker.internal:2999/liveclientdata yarn tauri dev
  ```

## テスト・チェック

```sh
yarn test                     # Rust の単体テスト（TS 型の再生成も行う）
yarn test -- -- --ignored     # yarn mock を起動した状態で、モックへの接続テストを実行
yarn build                    # tsc + vite build
cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

同じ内容を CI（`.github/workflows/ci.yml`）でも PR ごとに実行しています。

### Rust と TypeScript の型共有

フロントエンドに渡す Rust の型には `#[cfg_attr(test, derive(ts_rs::TS), ts(export))]` を付けています。`cargo test` を実行すると、`src/bindings/` に TypeScript の型が生成されます。Rust の型を変更したら `yarn test` を実行し、生成されたファイルもコミットしてください（差分が残っていると CI が失敗します）。

## ビルド

```sh
yarn app                  # macOS (Apple Silicon) 向け
yarn tauri build          # 実行中の OS 向け
```

リリース用のビルドは、`main` への push 時に `.github/workflows/desktop-app-build.yaml` が全 OS 向けに作成します。
