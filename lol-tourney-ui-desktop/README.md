# lol-tourney-ui-desktop

League of Legends の試合ステータス（ゲーム時間、ドラゴンやバロンの湧きタイマーなど）を表示する、大会配信用のデスクトップアプリです。Tauri 2（Rust）と React で作っています。

- データの取得元: ゲームクライアントの Live Client Data API（`https://127.0.0.1:2999/liveclientdata`）
- LoL の API・データに関するリファレンス: [docs/lol-dev-reference.md](docs/lol-dev-reference.md)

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

### 本物の試合を記録してシナリオにする

試合中（観戦・リプレイ中でも可）に実行します。1 秒ごとにファイルを上書き保存するので、Ctrl+C でいつ止めても記録は残ります。

```sh
yarn mock:record    # -> mock/scenarios/<timestamp>.json
```

### devcontainer から使う場合

LoL はホスト PC で動くため、コンテナ内の `127.0.0.1:2999` からはゲームに届きません。接続先をホストに向けてください。

```sh
DEV_LOL_API_URL=https://host.docker.internal:2999/liveclientdata yarn tauri dev
```

## テスト・チェック

```sh
yarn test                     # Rust の単体テスト（TS 型の再生成も行う）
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
