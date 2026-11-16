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
2. OBS で「ソース → ブラウザ」を追加し、URL に貼り付けます。幅 1920・高さ 1080 にしてください（オーバーレイはこのサイズで配置しています）。背景は透過されます。
3. Control Panel の Auto Switch を ON にすると、取得が始まります。

- チャンピオン・スキン・アイテム・スペル・ルーンの画像は Data Dragon（`ddragon.leagueoflegends.com`）から、フォント（見出しの Cinzel、文字の Noto Sans JP、数字の等幅フォント Roboto Mono）は Google Fonts から読み込むので、配信 PC がインターネットにつながっている必要があります。

### オーバーレイの構成

- 上部中央: スコアバー。左上と右上: バロン（グラブ・ヘラルド）とドラゴンのタイマー
  - ドラゴンのタイマーは常に右端。ドラゴンが取られた直後の 20 秒は「◯◯ 獲得」とチームの色で表示します
  - ソウルが確定すると、スコアバーのドラゴンの列で、ソウルを確定させたドラゴン（そのチームの 4 体目の属性ドラゴン）を金の輪で囲みます
  - バロンバフ・エルダーバフの残り時間は、バフを持つチームの側に出します（左の列が青、右の列が赤。アイコンとラベルはチームの色。バロン 3 分、エルダー 2 分 30 秒）
    - 青のバロンバフ・赤のエルダーバフは、そのオブジェクトのタイマーと同じ枠に出し、切れたらタイマーに戻ります
    - 青のエルダーバフはバロンの枠の下、赤のバロンバフはドラゴンの枠の下に追加で出します。このとき、そのオブジェクトの元の枠は、いつもの見た目のまま時間の代わりに「SLAIN」と出します
    - バフの枠はタイマーより 1.2 倍ほど横長で、枠線と背景にバフを持つチームの色を付けて目立たせています
    - バフの残り時間は秒数だけで、10 秒以下は小数第 1 位まで出します（1 秒ごとの更新の間も画面側で 0.1 秒刻みに進めます）
    - モックでは 40 分以降、7 分ごとに 3 通りの組み合わせを再生します（40:10 青・青、47:10 赤・赤、54:10 青エルダー・赤バロン）。試合は 60:00 の `GameEnd` で終わり、モックの時計はそこで止まります
  - バロンを取ったチームも、`BaronKill` が届けば自動、届かなければ Control Panel の「バロンの獲得」で手動入力します（バロンのタイマーにも使います）
  - インヒビターのパネルは、出るときに上から降りてきて、消えるときに上へ引っ込みます
  - どちらかのチームのインヒビターが壊れている間は、スコアバーの外側（そのチームの側）に、そのチームのインヒビター 3 本（トップ・ミッド・ボット）とネクサスタワー 2 本を出します。壊れているものは灰色になり、下に復活までの時間を出します（インヒビター 5 分、ネクサスタワー 3 分）
  - どちらのチームがドラゴンを取ったかは、ゲームから `DragonKill` が届けば自動で反映します。届かないとき（実際の試合では届かなかった）は、Control Panel の「ドラゴンの獲得」で、取った瞬間に「◯◯ が獲得」を押してください（押し間違えたら「取り消し」）。手動の場合、マップが変化する前の 2 体は属性不明として扱います。手動の記録は、新しい試合が始まると消えます
- 下部（全幅、高さ 244px）: 左から、チャンピオンの詳細カード、青チームのバナー、スタッツ表、赤チームのバナー、ミニマップの枠
  - 約 8 秒ごとに、全部が同時に次のレーンへ切り替わります。バナーは同じレーンの対面同士（スキンのローディング画像）、スタッツ表はその行を強調し、詳細カードは 1 周目に青チーム、2 周目に赤チームの選手を出します。切り替えは、古い表示がゆっくり（約 1.2 秒）フェードアウトする形です
  - スタッツ表の中央の列は、レーンごとの**アイテム金額の差**です（ゲームの API からゴールドは取れないため、持っているアイテムの価格の合計で比べています。価格は Data Dragon から読み込みます。手持ちの未使用ゴールドは入りません）
  - Control Panel の「プレイヤースタッツ」で、下部全体の表示・非表示を切り替えられます
- ゲーム画面中央のアナウンス（「Red team has slain the Hextech Drake!」など）を読み取る OCR を、Control Panel の「アナウンスの読み取り(OCR)」で ON にできます（Windows 専用）。ドラゴン（属性つき）・エルダー・バロン・リフトヘラルド・ヴォイドグラブの獲得を、手動入力と同じ記録に入れます。誤認識は同じカードの「取り消し」で戻せます
  - ゲームはボーダーレスかウィンドウモードで、画面に表示しておいてください（画面に映っているものを読みます。排他フルスクリーンは黒く読める場合があります）
  - ゲームの言語（English / 日本語）を Control Panel で選んでください。Windows にその言語の OCR 機能が入っている必要があります
- パネルの背景色は、Control Panel の「オーバーレイの背景色」で選べます（デフォルトは深いダークグレー `#1c1d22`）。パネルは半透明で重ねるので、実際は少し薄く見えます
- コントロールワードは持っている個数を、ステルスワード（トリンケット）は残りのチャージを、アイコンの右下に数字で出します（ほかのアイテムは 2 個以上のときだけ）。トリンケットのチャージは API の `count` をそのまま出しているので、実際の試合で正しい値が入るかは要確認です
- サモナースペルとアイテムは、クールダウン中に残り時間の割合だけ下からグレーになります。ただしゲームの API にはクールダウンがないので、今はモックのテストデータ（両チームの TOP のフラッシュ）でだけ動きます

下部はゲームの観戦画面の HUD の代わりに使う想定です。観戦画面では HUD（下部の選手情報など）を非表示にし、ミニマップだけを残して、右下の枠に合うようにミニマップの大きさ（設定のミニマップ スケール）を調整してください。枠の内側は透明なので、ゲームのミニマップがそのまま見えます。

## セットアップ

```sh
yarn install
```

## 開発

```sh
yarn tauri dev        # ゲームを起動中の PC で、本物のゲームにつないで開発
```

### モックで開発（ゲームなし）

`mock/server.mjs` はシナリオ再生型のモックです。ゲーム時間が進み、時刻に達したイベントだけが `eventdata` に現れます。`playerlist` の各プレイヤーのキル数も、それまでに再生された `ChampionKill` に合わせて増えます。`gamestats` の `mapTerrain` は、2 体目の `DragonKill` が再生されるまで `Default` になります。建物の名前は、実際のゲームと同じ形式（`Turret_TChaos_L2_P3_…_0` など）です。

`mock/db.json` の `playerlist` は、公式の `liveclientdata_sample.json` と同じ形です（アイテムは公式の `playeritems` の形で、名前と価格は Data Dragon の日本語データから取っています）。各プレイヤーの `items` は最終的なビルドで、スロット 0〜5 のアイテムが時間とともに 1 つずつ増えます（増える間隔は、モック専用の `mockItemEverySec` で選手ごとに設定。レスポンスには含めません）。青と赤は別のビルドなので、レーンごとのアイテム金額の差が時間とともに動きます。トリンケット（スロット 6）と消費アイテムは最初から持っています。

モックは `db.json`（または `MOCK_SCENARIO` のファイル）が変わると自動で読み直すので、デモデータを編集しても再起動は要りません。

`yarn mock:time` などは、`MOCK_URL` があればそこへ、なければ `DEV_LOL_API_URL` の向き先（devcontainer では compose の `mock`）へ、どちらもなければ `http://localhost:3999` へ送ります。時間を 30 秒以上巻き戻すと、アプリは新しい試合が始まったとみなして、手動で入力したドラゴンの記録を消します。

クールダウンは本物の API にはありません。表示を試すため、モックではサモナースペルやアイテムに `cooldownDemo: { total, period, offset }` を書くと、`period` 秒ごとに使ったものとして `cooldown: { remaining, total }` を返します（`db.json` では両チームの TOP のフラッシュに設定済み）。

```sh
yarn mock                                  # 0:00 から等倍で再生
MOCK_START=1450 MOCK_SPEED=10 yarn mock    # 24:10 から 10 倍速で再生
MOCK_SCENARIO=mock/scenarios/xxx.json yarn mock
MOCK_HIDE_EPIC_EVENTS=1 yarn mock          # 実際の試合と同じく、ドラゴン・バロン・ヘラルドのイベントを流さない（手動入力の確認用）

# 動いているモックの時間を変える（再起動不要）
yarn mock:time 25:00                       # 25:00 に移動（秒数 1500 でも可）
yarn mock:reset                            # 開始時刻（MOCK_START）に戻す
yarn mock:speed 10                         # 10 倍速（0 で一時停止、1 で等倍）
yarn mock:status                           # 今のゲーム時間と速さ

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

VS Code で dev container を開くと、開発用コンテナとモック（`mock` サービス）が起動します。コンテナ内の `DEV_LOL_API_URL` は最初からモックを向いているので、起動するだけで動きます。

```sh
cd /work/app && yarn tauri dev
```

| 見るもの | URL（ホストのブラウザで開く） |
|---|---|
| アプリの画面（Control Panel） | http://localhost:6080/vnc.html （noVNC。パスワードを聞かれたら `pass`） |
| オーバーレイ（Viewer） | http://localhost:1420/viewer.html |

Control Panel で Auto Switch を ON にすると、Viewer にモックのデータが表示されます。

本物のゲームはホスト PC で動くので、コンテナ内の `127.0.0.1:2999` からは届きません。本物のゲームにつなぐときは、接続先をホストに向けてください。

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
yarn app                  # macOS (Apple Silicon) 向けにローカルでビルド
yarn tauri build          # 実行中の OS 向けにローカルでビルド
```

## リリース

配布するのは macOS (Apple Silicon) 版と Windows 版です。バージョンのタグを push すると、`.github/workflows/desktop-app-build.yaml` が両方をビルドし、GitHub の下書きリリースに添付します。

1. バージョンを上げる PR を作ってマージする。`package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` の 3 か所を同じ値にする
2. `main` で、そのバージョンのタグを切って push する

   ```sh
   git tag app-v0.7.0 && git push origin app-v0.7.0
   ```

3. Actions の `publish` が終わったら、Releases にある下書き「App v0.7.0」の中身を確認し、Publish release を押す

- タグと `tauri.conf.json` のバージョンが一致しないと、ビルドは失敗します。
- Actions タブから手動で実行することもできます（workflow_dispatch）。
- コード署名をしていないので、初めて起動するときに OS の警告が出ます。macOS は右クリック →「開く」、Windows は「詳細情報」→「実行」で起動できます。
