# LOL TOURNEY UI

League of Legends の大会配信用デスクトップアプリです。試合の情報を集めて、OBS に載せる画面（オーバーレイ・バンピック・リプレイ）を出します。Tauri 2（Rust）と React（TypeScript・Tailwind）で作っています。配信で使うのは Windows です（OCR と録画は Windows 専用）。

アプリのコードは [`app/`](app/) にあり、`yarn` などのコマンドは `app/` で実行します。LoL の API とデータの細かい仕様は [app/docs/lol-dev-reference.md](app/docs/lol-dev-reference.md) にまとめています。

## 画面

| 画面 | 中身 | 開き方 |
|---|---|---|
| Control Panel | 操作用。タブは「設定」（試合前の準備）「操作」（試合中の操作）「手動調整」（取りこぼしの修正）「ログ・アイコン」（確認用） | アプリのウィンドウ |
| オーバーレイ | 試合中の上部バー・タイマー・下部スタッツ。背景は透過 | `http://localhost:3939/` |
| バンピック | チャンピオンセレクト。背景つき | `http://localhost:3939/draft` |
| メイヘム | ARAM: メイヘムのチャンピオンセレクト。背景つき | `http://localhost:3939/draft-aram` |
| リプレイ | 保存した直前の場面を再生 | `http://localhost:3939/replay` |
| リザルト | 試合後の勝利チームと結果 | `http://localhost:3939/result` |

OBS には、どれも幅 1920・高さ 1080 のブラウザソースとして追加します。URL は Control Panel の「設定」タブからコピーできます。

### OBS のシーン

シーンを 4 つ作り、それぞれにアプリの画面を 1 つずつ置きます。インゲームだけは、ゲーム画面の上にオーバーレイを重ねます。ARAM: メイヘムの試合では、バンピックのシーンに `/draft` の代わりに `/draft-aram` を置きます（下の「メイヘムの画面」）。

OBS 用の素材は [`assets/`](assets/) にあります（バンピック画面と同じ雰囲気）。

| ファイル | 使い方 |
|---|---|
| `stinger.webm` | シーントランジションの「スティンガー」に設定。背景透過・1.2 秒。トランジションポイントは「時間」で 600ms（画面が覆われる 0.43〜0.73 秒の間） |
| `replay-background.png` | リプレイのシーンの背景（画像ソース）。その上にリプレイのブラウザソースを置き、「変換の編集」で位置 192, 150・サイズ 1536×864（金の枠の中）にする |

素材は `assets/make-assets.sh` で作り直せます（ImageMagick と ffmpeg を使用）。

```mermaid
flowchart LR
  subgraph app["アプリ（localhost:3939）"]
    draftV["/draft<br>バンピック"]
    overlayV["/<br>オーバーレイ"]
    replayV["/replay<br>リプレイ"]
    resultV["/result<br>リザルト"]
  end
  subgraph obs["OBS のシーン"]
    s1["バンピック"]
    s2["インゲーム<br>（ゲーム画面＋オーバーレイ）"]
    s3["リプレイ"]
    s4["リザルト"]
  end
  game["ゲーム画面（観戦）"]
  draftV --> s1
  overlayV --> s2
  game --> s2
  replayV --> s3
  resultV --> s4
```

### 試合の流れとシーンの切り替え

```mermaid
flowchart LR
  lobby(["ロビー"]) --> champ["チャンピオンセレクト"]
  champ --> load["ロード・試合"]
  load -- 見どころ --> rep["直前の場面を保存して流す"]
  rep -- 終わったら戻す --> load
  load --> fin["試合終了"]
  fin -- 次の試合 --> lobby

  champ -.-> S1[["シーン：バンピック"]]
  load -.-> S2[["シーン：インゲーム"]]
  rep -.-> S3[["シーン：リプレイ"]]
  fin -.-> S4[["シーン：リザルト"]]
```

- バンピック：ロビーにいる間は待機画面、チャンピオンセレクトが始まると自動でドラフトに変わり、ロードから試合中も最後のドラフトのまま残ります。
- インゲーム：「データ取得」を ON にしておくと、試合が始まった時点で表示が始まります。
- リプレイ：「操作」タブで直前 15 / 20 / 30 秒を保存してからシーンを切り替えます。シーンに切り替わるたびに、キュー（なければ最新の動画）を再生します。
- リザルト：試合が終わったら切り替えます。勝利チームを見せてから結果を表示します（下の「リザルト画面」）。

## 仕組み

```
LoL ゲームクライアント（Live Client Data API :2999） ─ 1 秒ごと ─┐
League クライアント（LCU、チャンピオンセレクト）    ─ 0.5 秒ごと ┤
画面の読み取り（OCR：アナウンス・スコアボード）              ┤→ Rust の Tracker が状態（ViewState）を 1 つだけ持つ
録画（ffmpeg）                                               ┘        │
                                                                     ├─ Tauri イベント → Control Panel
                                                                     └─ ローカルサーバー :3939 → オーバーレイ・バンピック・リプレイ
                                                                          （/api/state、/ws で状態を配信）
```

- 状態を持つのは Rust 側だけです。ページを読み込み直しても、OBS を開き直しても同じものが出ます。
- サーバーは `127.0.0.1` だけで待ち受けます（同じ PC の OBS から読む前提）。

### どの値をどこから取っているか

| 値 | 取り方 | 補足 |
|---|---|---|
| ゲーム内時刻・マップの属性 | Live Client Data API（`gamestats`） | 1 秒ごと |
| 選手・チャンピオン・レベル・K/D/A・アイテム・スペル・ルーン・スキン・デス中の残り時間 | Live Client Data API（`playerlist`） | |
| キル・タワー・インヒビター・試合終了 | Live Client Data API（`eventdata`） | 今の時刻より後のイベントは使わない（リプレイの巻き戻し） |
| 累計ゴールド・CS・シャットダウンゴールド | OCR（観戦画面下部のスコアボード） | Windows のみ。1 秒ごと。読めないときは CS は API、ゴールドはアイテムの価格の合計 |
| ドラゴン（属性）・エルダー・バロン・ヘラルド・グラブの獲得 | OCR（画面中央のアナウンス）か Control Panel の手入力 | API のイベント（`DragonKill` など）は観戦では届かない。届けば合わせて使う。記録は試合ごとに保存（`usecase/timeline.rs`） |
| タイマー・ソウル・バフの残り時間・インヒビターとネクサスタワーの復活 | アプリで計算 | 上の獲得・破壊の時刻から |
| レーンごとのゴールド差・チームのゴールド | アプリで計算 | 累計ゴールド（なければアイテムの価格）から |
| バンピック（ピック・バン・残り時間・ロール・スキン・選手名） | LCU（`/lol-champ-select/v1/session`） | 0.5 秒ごと。観戦者として参加 |
| メイヘムのピック（チャンピオン・スキン・スペル・選手名・ベンチ・残り時間） | LCU（同じ `/lol-champ-select/v1/session`） | バンピックと同じ取得で、画面だけが別 |
| ロビーか試合中か（バンピック画面の待機表示） | LCU（`/lol-gameflow/v1/gameflow-phase`） | |
| 試合後の結果（勝敗・与ダメージ・1 分ごとの推移） | LCU（試合履歴・時系列） | 取れないときは試合中の記録。勝敗はネクサスタワーか Control Panel |
| チーム名・オーバーレイの背景色 | Control Panel | |
| チャンピオン・アイテムなどの画像と名前、アイテムの価格 | Data Dragon | 実行時に読み込む。画像は PC に保存して使い回す |
| ロールのアイコン | Community Dragon | 実行時に読み込む |
| 観戦画面の表示（UI の出し入れ・視界の広さ） | Replay API（`/replay/render`） | 読み書き。`game.cfg` の設定が必要 |
| リプレイの映像と音 | ffmpeg（ゲームのウィンドウを録画） | Windows のみ |

## メイヘムの画面

ARAM: メイヘムにはバン・ロール・ピックの順番・サイド選択が無いので、バンピックとは別の画面（`/draft-aram`）にしています。

- 各チームの 5 人を、ロビー順に縦長のカードで並べます。選手名は最初から出します。
- ピック中（15 秒）は、全員が同時に、配られたカードから 1 体を選びます。カードは通常 2 枚で、「祝福」が出た選手には 3 枚目があります。選ぶ前は「PICKING」、カードを選んだ時点でチャンピオンの絵・名前・サモナースペルが出ます。時間内に選ばなかった選手は、ピックの終わりに 1 体が決まります。
- そのあとのファイナライズ（30 秒）で起きる、ベンチとの交換、スキンとスペルの変更も、そのまま反映します。
- ベンチ（選ばれなかったカードと、交換で手放されたチャンピオン）は、カードの下に並びます。ベンチはチームごとにあり、最大 10 体です。選手がカードを選ぶたびに残りのカードが入るので、ピック中から出ます。
- カードの絵は、Data Dragon の `centered`（顔が中央に来るように切られたスプラッシュアート、1280×720）の中央を使います。標準スキン 173 体と、ほかのスキン 180 枚を並べて、顔が中央の帯に入ることを確認しました（2026-12）。`centered` が無いスキン（確認した 353 枚のうち 6 枚）はロード画面の縦長の絵、それも無いとき（クロマなど）は標準スキンの絵にします。
- 顔が中央から外れているスキンは、`app/src/components/mayhem/MayhemBoard.tsx` の `CENTERED_ART_FOCUS` に、見せる横位置を `"Jinx_29": "56%"` の形で足します（50% が中央）。
- データの形は、2026-12-04 にカスタムのメイヘム（queue 3270）へ選手として入って記録したものと、クライアントの型定義・設定・ピック画面のコード（パッチ 16.23）で確かめたものです（[docs/lol-dev-reference.md](app/docs/lol-dev-reference.md)）。メイヘムのカスタムは観戦できます（ロビーの観戦枠は 4 人。ロビーを作るときに観戦を許可します）。
- 観戦者に届くベンチの中身は確認できていません。セッションにはベンチが 1 つしか無く、どちらのチームのものが入るか（または空か）は資料から決まりませんでした。画面は、届いたベンチをそのまま 1 列で出します。モック（`mock/lcu/mayhem.mjs`）は、両チームのピックと、ブルー側のベンチが見える前提です。

## リザルト画面

- 試合中（「データ取得」が ON の間）に、選手ごとの KDA・CS・アイテム・視界スコア、チームのオブジェクト、1 分ごとの CS とゴールドを記録します。記録はゲームが始まったときに新しくなり、次の試合まで残ります。バンはバンピックの画面から取ります。
- 試合後は、League クライアントの試合履歴と時系列（`/lol-match-history/v1/games/<id>`・`game-timelines/<id>`）を取りに行き、取れたらそちらの数字を使います（観戦でも取れます。試合直後はまだ無いので、5 秒ごとに最大 10 分取り直します）。取れるまでは「MATCH END」（決着）で止まります。
- 取れなかったときは、試合中の記録で表示します。勝利チームは、試合終了の時点で片方だけネクサスタワーが 2 本とも壊れていればその相手とし、Control Panel の「リザルト画面」で選ぶこともできます（選ぶと待たずに進みます。選んだものがいちばん優先）。
- ロールはクライアントのデータに無いので、試合中に記録した並び（またはロビー順）を使います。

## 観戦画面の操作（Replay API）

観戦中のゲームの Replay API（`https://127.0.0.1:2999/replay/render`）で、ゲームの表示を切り替えます。ゲームの `Config\game.cfg` の `[General]` に `EnableReplayApi=1` を書き足しておく必要があります（LCU からは設定できません）。リアルタイムの観戦で使えます。

- **UI 自動設定**（タブの上のスイッチ）: ON にすると、観戦画面を配信用の表示にします。2 秒ごとに今の表示を読み（`GET /replay/render`）、配信用の設定と違う項目だけを送ります。変わっていなければ読むだけです（新しい試合が始まったときなどに直します）
  - 消すもの: 上のスコアバー・チャット・オブジェクトのタイマー・タイムライン
  - 残すもの: スコアボードとアナウンス（OCR が読むため）
  - 視界の広さ（下記）も保ちます
- 「操作」タブの「観戦画面の操作」:
  - **クリーン画面**: ゲームの UI をミニマップだけにし、1 秒後にオーバーレイ下部の成績表と左右のチャンピオン画像を下へ隠します（OFF のときはそれらを先に戻し、1 秒後にゲームの UI を戻します。ゲームの下の表示が切り替わる様子を隠すため）。上部のバーと、下部の左端の詳細カード・ミニマップの枠は残ります。スコアボードを消すので OCR は止まります
  - **視界の広さ**: 望遠（視野 30）／通常（50、最初はこれ）／広角（60）／自由。2 秒かけてなめらかに変えます（ゲームの元の視野は 40）。「自由」はアプリが視野に触れず、観戦者の操作に任せます。ゲーム側で視野が変えられた（40 でも選んだ値でもない）ときも、自動で「自由」になります
- スコアボードの表示（アイテム／ゴールド。ゲームでは X キー）を切り替える API はありません
- モックは `/replay/render` も返し、変更をログに出します

## ディレクトリ

```
app/
  src-tauri/src/
    repository/   外部から読む（Live Client Data API、LCU）
    usecase/      読んだものから表示用のデータを作る（ドラゴン・バロン・ゴールド・ドラフトなど）
    ocr/          画面の読み取り（アナウンス、スコアボード。Windows OCR）
    replay/       録画と保存（ffmpeg）
    state.rs      Tracker：取得のループと状態
    server.rs     OBS 向けのローカルサーバー
  src/
    pages/        各画面の入口（App = Control Panel、viewer、draft、mayhem、replay、result）
    components/   画面の部品（overlay/ がオーバーレイ、draft/ がバンピック、mayhem/ がメイヘム、result/ がリザルト）
    bindings/     Rust から生成した TypeScript の型（手で編集しない）
  mock/           ゲームクライアントと LCU のモック
  docs/           LoL の API・データのリファレンス
assets/             素材（OBS 用のトランジション、リプレイの背景）と、それを作るスクリプト
.github/workflows/  CI・リリース・PR の試しビルド
.devcontainer/      開発用コンテナ（noVNC つき）とモック
```

## 配信で使う

1. アプリを起動し、「設定」タブの URL を OBS のブラウザソースに設定する（上の表）。
2. 「データ取得」を ON にする。Windows では「画面の読み取り」（OCR）と、必要なら「録画」も ON にする。
3. バンピックを出すときは、配信 PC の League クライアントでカスタム試合に**観戦者として**参加する。

ゲーム側の設定（OCR と録画のため）:

- ボーダーレスかウィンドウモードにする（排他フルスクリーンは黒く映ることがある）。
- 1920×1080、HUD の大きさは標準のまま。下部のスコアボードは表示したままにする（OBS ではオーバーレイの下に隠れる）。
- ミニマップは、オーバーレイ右下の枠（内側およそ 260×262px）に合う大きさにする。
- ゲームの言語を「設定」タブで選ぶ（日本語 / English）。Windows にその言語の OCR 機能が要る。

そのほか:

- 画像（Data Dragon）とフォント（Google Fonts）をネットから読むので、インターネットが要ります。チャンピオンのアイコンとデフォルトスキンは起動時にまとめて保存し（初回は約 15MB）、ほかの画像も一度読んだら保存します（アプリのキャッシュフォルダの `ddragon/`。消しても取り直します）。
- LCU は Riot の非公式 API です。接続情報は League クライアントの `lockfile` から読みます（見つからないときは `LCU_LOCKFILE` で場所を指定）。
- 保存先はアプリのデータフォルダです（記録 `timeline.json`、リザルト `result.json`・`last-match.json`・`last-timeline.json`、録画 `replays/`、録画の設定 `replay-settings.json`）。

## 開発

この節のコマンドとパスは `app/` からです。

```sh
cd app
yarn install
yarn mock                                                         # ターミナル 1：モック（:3999）
DEV_LOL_API_URL=http://localhost:3999/liveclientdata DEV_AUTO_TRACK=1 yarn tauri dev   # ターミナル 2
```

開発中の画面は Vite（:1420）から開きます：`/viewer.html`（オーバーレイ）、`/draft.html`（バンピック）、`/draft-aram.html`（メイヘム）、`/replay.html`（リプレイ）、`/result.html`（リザルト）。本物のゲームにつなぐときは `DEV_LOL_API_URL` を付けずに `yarn tauri dev` です。

### devcontainer

VS Code で開くと、開発用コンテナとモック（compose の `mock`）が起動し、`DEV_LOL_API_URL` は最初からモックを向いています。`cd /work/app && yarn tauri dev` だけで動きます。

- Control Panel：ホストのブラウザで `http://localhost:6080/vnc.html`（noVNC、パスワード `pass`）
- オーバーレイ：`http://localhost:1420/viewer.html`
- ホストの本物のゲームにつなぐ：`DEV_LOL_API_URL=https://host.docker.internal:2999/liveclientdata yarn tauri dev`
- compose のモックは `mock/server.mjs` などを書き換えても読み直しません。変えたらホスト側で `mock` コンテナを再起動するか、コンテナ内で `yarn mock` を起動し、`DEV_LOL_API_URL=http://localhost:3999/liveclientdata` を付けてアプリを起動します。

### モック

`mock/server.mjs` はシナリオ（`mock/db.json`）を時間どおりに再生します。時刻に達したイベントだけが返り、キル数・アイテム・ゴールドも時間とともに増えます。`db.json` を編集すると自動で読み直します。バンピック（`mock/lcu/draft.mjs`）も再生します。ARAM: メイヘムのチャンピオンセレクト（`mock/lcu/mayhem.mjs`）に切り替えることもできます。

```sh
MOCK_START=1450 MOCK_SPEED=10 yarn mock   # 24:10 から 10 倍速
MOCK_HIDE_EPIC_EVENTS=1 yarn mock         # ドラゴン・バロン・ヘラルドのイベントを流さない（本物の試合と同じ。手入力・OCR の確認用）
MOCK_SCENARIO=mock/scenarios/xxx.json yarn mock
MOCK_DRAFT=mayhem yarn mock               # バンピックの代わりに、ARAM: メイヘムのチャンピオンセレクトを再生

yarn mock:time 25:00    # 時刻を移動（巻き戻しの確認にも）
yarn mock:speed 10      # 速さ（0 で一時停止）
yarn mock:reset         # 開始時刻に戻す
yarn mock:status
yarn mock:record        # 本物の試合（観戦・リプレイ可）を記録 → mock/scenarios/<timestamp>.json

curl localhost:3999/mock/draft/reset         # バンピックを最初から
curl "localhost:3999/mock/draft/step?n=20"   # n 手目へ（20 でファイナライズ）
curl localhost:3999/mock/draft/lobby         # ロビーに戻った状態（待機画面）
curl "localhost:3999/mock/draft/mode?m=mayhem"   # メイヘムに切り替えて最初から（m=tournament で戻す）
curl "localhost:3999/mock/draft/time?t=20"       # 開始から t 秒へ（メイヘムは 15 秒でファイナライズ）
```

試合が終わる（`GameEnd`）と、モックは試合履歴と時系列も 15 秒後から返します（ゲーム ID 4242）。

本物の API に無い値は、`db.json` のモック専用の項目で出しています：`totalGold`・`mockGoldPerMin`（累計ゴールド）、`shutdownGold`（賞金首）、`cooldownDemo`（スペル・アイテムのクールダウン）、`mockItemEverySec`（アイテムが増える間隔）。

### 環境変数

| 変数 | 用途 |
|---|---|
| `DEV_LOL_API_URL` | ゲームクライアントの接続先（モックなど） |
| `DEV_LCU_URL` | LCU の接続先（省略時は `DEV_LOL_API_URL` のモックの `/lcu`） |
| `DEV_AUTO_TRACK` | 起動時から「データ取得」を ON |
| `VIEWER_PORT` | ローカルサーバーのポート（既定 3939） |
| `LCU_LOCKFILE` | League クライアントの `lockfile` の場所 |
| `REPLAY_TEST_SOURCE` | Windows 以外でテスト映像を録画（`FFMPEG_PATH` で ffmpeg を指定） |
| `REPLAY_ENCODER` | 録画のエンコーダーを名前で固定 |

### テスト・チェック

```sh
yarn test        # Rust の単体テスト（src/bindings の TypeScript の型も作り直す）
yarn build       # tsc + vite build
cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

CI（`.github/workflows/ci.yml`）でも PR ごとに同じことを実行します。フロントエンドに渡す Rust の型を変えたら `yarn test` を実行し、生成された `src/bindings/` もコミットしてください（差分が残ると CI が失敗します）。

### 実装のときの注意

- OBS のブラウザは古い Chromium のことがあるため、CSS の `translate` プロパティ（Tailwind 4 の `translate-*`）は使わず、`transform` か flex・grid で配置する。
- オーバーレイは 1920×1080 の固定の舞台に配置しています（`components/Viewer.tsx`）。
- 録画の ffmpeg は、Windows で `tauri dev` / `tauri build` の前に `yarn fetch-ffmpeg` が自動で取ってきます（`src-tauri/binaries/`、git 管理外）。

## ビルドとリリース

```sh
yarn tauri build   # Windows で実行して、インストーラーを作る
```

**バージョンを上げた PR を `main` にマージすると、自動でリリースされます**（`.github/workflows/desktop-app-build.yaml`）。

- `app/package.json`・`app/src-tauri/tauri.conf.json`・`app/src-tauri/Cargo.toml`（と `Cargo.lock`）のバージョンをそろえて上げる。そろっていないと止まる。
- Windows 版だけをビルドし（配信 PC は Windows のため）、マージした PR の一覧を説明文にして公開する（タグ `app-v<バージョン>`）。
- ビルドが失敗したときは下書きのまま残る。Actions から再実行すると、同じ下書きを使ってやり直す。
- マージ前に配信 PC で試したいときは、PR に `build` ラベルを付けると Windows のインストーラーを作ります（Actions の成果物、リリースはしない。`.github/workflows/pr-build.yml`）。
- コード署名をしていないので、初回起動時に Windows の警告が出ます（「詳細情報」→「実行」で起動できます）。

## ライセンス

このリポジトリのコードは [MIT License](LICENSE) です。誰でも無料で使い・改変し・配布できます（著作権表示とライセンス文は残してください）。

- Windows 版に同梱している ffmpeg は GPL v3 です（別のプログラムとして実行するだけなので、アプリのコードは MIT のまま）。ライセンス文はインストール先の `licenses/` に入ります。
- ゲームの画像・データ（Data Dragon など）は Riot Games のもので、MIT の対象外です。このアプリは Riot Games の公認ではありません。
- 詳しくは [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) を見てください。

LOL TOURNEY UI isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
