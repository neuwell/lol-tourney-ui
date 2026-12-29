# LOL TOURNEY UI

League of Legends の大会配信用デスクトップアプリです。試合の情報を集めて、OBS に載せる画面（オーバーレイ・バンピック・リプレイ）を出します。Tauri 2（Rust）と React（TypeScript・Tailwind）で作っています。配信で使うのは Windows です（OCR と録画は Windows 専用）。

アプリのコードは [`app/`](app/) にあり、`yarn` などのコマンドは `app/` で実行します。LoL の API とデータの細かい仕様は [app/docs/lol-dev-reference.md](app/docs/lol-dev-reference.md) にまとめています。

## 画面

| 画面 | 中身 | 開き方 |
|---|---|---|
| Control Panel | 操作用。タブは「設定」（試合前の準備）「操作」（試合中の操作）「手動調整」（取りこぼしの修正）「ログ・アイコン」（確認用） | アプリのウィンドウ |
| オーバーレイ | 試合中の上部バー・タイマー・下部スタッツ。背景は透過 | `http://localhost:3939/` |
| バンピック | チャンピオンセレクト。背景つき | `http://localhost:3939/draft` |
| リプレイ | 保存した直前の場面を再生 | `http://localhost:3939/replay` |
| リザルト | 試合後の勝利チームと結果 | `http://localhost:3939/result` |

OBS には、どれも幅 1920・高さ 1080 のブラウザソースとして追加します。URL は Control Panel の「設定」タブからコピーできます。

### OBS のシーン

シーンを 4 つ作り、それぞれにアプリの画面を 1 つずつ置きます。インゲームだけは、ゲーム画面の上にオーバーレイを重ねます。

この 4 つのシーンは、Control Panel の「設定」タブの「OBS を設定する」でまとめて用意できます。選んだフォルダーに次の 3 つを保存するので、OBS の「シーンコレクション」→「インポート」で `LOL TOURNEY UI.json` を読み込み、そのシーンコレクションに切り替えます（`src-tauri/src/obs_files.rs`）。

- `LOL TOURNEY UI.json`：4 つのシーン（ゲーム画面の取り込み、ブラウザソース、リプレイの配置）、スティンガー、デスクトップ音声。マイクは入れていません
- `replay-background.png`・`stinger.webm`：OBS がこの場所から読み続けるので、フォルダーは移動しない

基本解像度は 1920×1080 が前提です。もう一度インポートすると、OBS は別の名前（末尾に番号）のシーンコレクションとして追加します。

自分でシーンを作るときの素材は [`assets/`](assets/) にあります（バンピック画面と同じ雰囲気）。

| ファイル | 使い方 |
|---|---|
| `stinger.webm` | シーントランジションの「スティンガー」に設定。背景透過・1.2 秒。トランジションポイントは「時間」で 600ms（画面が覆われる 0.43〜0.73 秒の間） |
| `replay-background.png` | リプレイのシーンの背景（画像ソース）。その上にリプレイのブラウザソースを置き、「変換の編集」で位置 192, 150・サイズ 1536×864（金の枠の中）にする |

素材は `assets/make-assets.sh` で作り直せます（ImageMagick と ffmpeg を使用）。

OBS とつなぐと、シーンの切り替えも Control Panel からできます（下の「OBS 連携」）。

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
- リプレイ：「操作」タブで直前 15 / 20 / 30 秒を保存してからシーンを切り替えます。シーンに切り替わるたびに、キュー（なければ最新の動画）を再生します。動画は試合ごとに、試合の開始日時（分単位）のフォルダに分けて保存します（例: `replays/2026-12-27_1432/`）。保存先は一番新しいフォルダで、今の試合がそれより 10 分以上あとに始まっていれば新しいフォルダを作ります。一覧と再生の対象は、一番新しいフォルダの動画だけです。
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
| ロビーか試合中か（バンピック画面の待機表示） | LCU（`/lol-gameflow/v1/gameflow-phase`） | |
| 試合後の結果（勝敗・与ダメージ・1 分ごとの推移） | LCU（試合履歴・時系列） | 取れないときは試合中の記録。勝敗はネクサスタワーか Control Panel |
| チーム名・シリーズの勝ち数 | Control Panel | 保存して次の起動でも使う（アプリのデータフォルダの `match.json`）。勝ち数は手動（BO1 では表示しない） |
| オーバーレイの背景色 | Control Panel | |
| チャンピオン・アイテムなどの画像と名前、アイテムの価格 | Data Dragon | 実行時に読み込む。画像は PC に保存して使い回す |
| ロールのアイコン | Community Dragon | 実行時に読み込む |
| 観戦画面の表示（UI の出し入れ・視界の広さ） | Replay API（`/replay/render`） | 読み書き。`game.cfg` の設定が必要 |
| リプレイの映像と音 | ffmpeg（ゲームのウィンドウを録画） | Windows のみ |

## リザルト画面

- 試合中（「データ取得」が ON の間）に、選手ごとの KDA・CS・アイテム・視界スコア、チームのオブジェクト、1 分ごとの CS とゴールドを記録します。記録はゲームが始まったときに新しくなり、次の試合まで残ります。バンはバンピックの画面から取ります。
- 試合後は、League クライアントの試合履歴と時系列（`/lol-match-history/v1/games/<id>`・`game-timelines/<id>`）を取りに行き、取れたらそちらの数字を使います（観戦でも取れます。試合直後はまだ無いので、5 秒ごとに最大 10 分取り直します）。取れるまでは「MATCH END」（決着）で止まります。
- 取れなかったときは、試合中の記録で表示します。勝利チームは、試合終了の時点で片方だけネクサスタワーが 2 本とも壊れていればその相手とし、Control Panel の「リザルト画面」で選ぶこともできます（選ぶと待たずに進みます。選んだものがいちばん優先）。
- 次の試合のために「Blue ⇄ Red 入れ替え」を押しても、終わった試合のリザルトは、その試合のときのサイドで表示します。
- ロールはクライアントのデータに無いので、試合中に記録した並び（またはロビー順）を使います。

## OBS 連携

OBS 28 以降に入っている WebSocket サーバー（obs-websocket）につないで、Control Panel からシーンを切り替えます（`src-tauri/src/obs.rs`）。

1. OBS の「ツール」→「WebSocket サーバー設定」で「WebSocket サーバーを有効にする」を ON にし、「接続情報を表示」でパスワードを確かめる。
2. Control Panel の「設定」タブ「OBS 連携」にポートとパスワードを入れ、一番上の「OBS 連携」を ON にする（つながらないときやシーンが足りないときは、「設定のヒント」に直し方が出ます）。
3. 各画面に当たる OBS のシーンを選ぶ（最初は「バンピック」「インゲーム」「リプレイ」「リザルト」）。OBS でシーンの名前を変えても付いていきます。

できること:

- **シーンの切り替え**: 「操作」タブの 4 つのボタンを 0.5 秒長押し（誤クリック防止）。放送中のシーンが赤くなります（OBS 側で切り替えても反映）。
- **保存して流す**: 直前 15 / 20 / 30 秒を保存し、そのままリプレイのシーンに切り替えて流します。キューがあっても、保存した動画だけを流します（キューは残ります）。
- **リプレイが終わったら戻る**（最初は ON）: 全部再生し終わったら、リプレイの前に映していたシーンに戻ります。途中で手動で切り替えたときは何もしません。
- **バンピックと試合の開始で切り替える**（最初は OFF）: チャンピオンセレクトが始まるとバンピックへ、試合が始まるとインゲームへ切り替えます。インゲームへは、バンピックを映しているときだけ切り替えます。リザルトへは切り替えません（決着の場面をいつまで映すかは人が決めるため）。「データ取得」が ON のときだけ働きます。

リプレイのブラウザソースは「シーンがアクティブになったときにブラウザを更新」を ON にしておいてください。パスワードはアプリのデータフォルダの `obs-settings.json` に、暗号化せずに保存します。

## 観戦画面の操作（Replay API）

観戦中のゲームの Replay API（`https://127.0.0.1:2999/replay/render`）で、ゲームの表示を切り替えます。ゲームの `Config\game.cfg` の `[General]` に `EnableReplayApi=1` を書き足しておく必要があります（LCU からは設定できません）。リアルタイムの観戦で使えます。

- **UI 自動設定**（タブの上のスイッチ）: ON にすると、観戦画面を配信用の表示にします。ON にしたときと、その後 5 秒ごとに今の表示を読み（`GET /replay/render`）、配信用の設定と違う項目だけを送ります。変わっていなければ読むだけです（新しい試合が始まったときなどに直します）
  - 消すもの: 上のスコアバー・チャット・オブジェクトのタイマー・タイムライン
  - 残すもの: スコアボードとアナウンス（OCR が読むため）
  - 視界の広さ（下記）も保ちます
- 「操作」タブの「観戦画面の操作」:
  - **クリーン画面**: ゲームの UI をミニマップだけにし、1 秒後にオーバーレイ下部の成績表と左右のチャンピオン画像を下へ隠します（OFF のときはそれらを先に戻し、1 秒後にゲームの UI を戻します。ゲームの下の表示が切り替わる様子を隠すため）。上部のバーと、下部の左端の詳細カード・ミニマップの枠は残ります。スコアボードを消すので OCR は止まります
  - **視界の広さ**: 望遠（視野 30）／通常（50、最初はこれ）／広角（60）／自由。押したときに一度で変えます（段階的に変えると、実機ではぐらついて見えたため）（ゲームの元の視野は 40）。「自由」はアプリが視野に触れず、観戦者の操作に任せます。ゲーム側で視野が変えられた（40 でも選んだ値でもない）ときも、自動で「自由」になります
  - **チャンピオンの選択**: 10 人のボタンを押すと、その人にカメラを合わせ、ゲームの左下にステータスを出します（`selectionName`、`cameraMode: "fps"`、`cameraAttached: true`、`selectionOffset`（後ろ上 `y: 1800, z: -1200`）、`cameraRotation`（見下ろす角度 `y: 56`）、`fieldOfView`（視界の広さの 30・50・60。「自由」ならゲームの今の値）。実機で追従を確認した値で、`fieldOfView` も一緒に送らないと効きません）。Control Panel が前面にある間は、ゲームと同じ 1〜5（Blue）・Q〜T（Red）のキーでも選べます。1 秒に 20 回ほど確かめ、選択が外れたりカメラが `fps` でなくなったりしたら、すぐ選び直します（ゲームのオートカメラが裏で動いていると取り戻されるため）。取り戻されたら「設定のヒント」に、オートカメラを外す手順と game.cfg の `[Replay] EnableDirectedCamera=0`（実機未確認）を出します。「オートに戻す」は選択と追従を外し、視野を保ったまま `top` に戻します。「ゲームのカメラキー（S／D）」が ON（最初は ON）の間は、オートの状態から最初に選んだときだけゲームに S キー（マニュアルカメラ）を送り（続けて別の人を選んでも送りません）、「オートに戻す」で D キー（オートカメラ）を送ります（Replay API ではカメラの種類を切り替えられないため。キーはゲームの初期設定で、キーボード上の位置で送るので日本語入力でも効きます）。送る瞬間だけゲームのウィンドウを前面に出し、すぐ元の画面に戻します（Windows のみ、**実機では未確認**）
  - **ステータス**: ゲームの左下に、チャンピオンのステータスを出します。最初から ON です。Blue の TOP〜SUP、Red の TOP〜SUP の順に、6 秒ごとに切り替えます。`selectionName` で選び、`cameraAttached: false` でカメラを追従させません。オートカメラが切り替わると選択が外れてステータスが消えるので、1 秒に 20 回ほど確かめて、変わっていたら選び直します（`/replay/sequence` なら消えませんが、オートカメラもマウスでのカメラ移動も止まるので使いません）。ON の間はオーバーレイ左下の詳細カードを消し、ゲーム純正の操作パネル（オートカメラ・戦場の霧）にはフタをし、ステータスの金色の縁を細い枠で覆い（枠は消えないので、選び直すときのちらつきが目立ちにくくなります。位置は 1920×1080・標準の HUD サイズに合わせています）、Blue のチャンピオン画像をステータスの幅に合わせて狭めます。クリーン画面の間は休みます。Replay API につながっていない間は、詳細カードを出したままにします
  - **カメラ**: 「ドラゴンピット」「バロンピット」は、ピットにリバーが入るところ（ピットの中心からマップ中央の方へ 750）を中心に、自由カメラが左下から反時計回りに 60° を 6 秒かけて回って映します。終わりはマップの上を向き、普段のカメラと同じ向きになります（半径 2400、高さ 1830。値は `app/src-tauri/src/usecase/spectator.rs` の `DRAGON_PIT`・`BARON_PIT` にあります）。ゲームの `/replay/sequence` に 0.25 秒ごとのキーフレームを一度に渡し、間の動きはゲームが毎フレーム描くので、なめらかに動きます。最初と最後の 2 秒はゆっくり動き出し、ゆっくり止まります。ゲーム時間が終わりに届くと（一時停止中は待ちます）キーフレームを外して普段のカメラに戻ります。戻るときは、何もない場所が映らないよう、すぐチャンピオンにカメラを付けます。選んでいるチャンピオンがいればその人、いなければ有利なチーム（ゴールド、読めなければキル数、次にタワー数。同じならブルー）のジャングル、その人が倒れていれば相手のジャングル、次にピットの近くのレーン（ドラゴンはミッド・ボット・サポート・トップ、バロンはミッド・トップ・サポート・ボットの順。有利なチームが先）の、生きている人です。オートカメラが動き出すまでのつなぎとして、6 秒（ステータスの順番表示の 1 回分）はその人に付けたままにします。「通常に戻す」でもすぐ戻ります。カメラの演出中は、チャンピオンの選択とステータスの表示は休みます（チャンピオンを押すと演出が終わります）。アプリの終了時もキーフレームを外します。ゲーム開始から 10 秒間は押せません（読み込み中に押すとゲームが固まることがあったため）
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
    pages/        各画面の入口（App = Control Panel、viewer、draft、replay、result）
    components/   画面の部品（overlay/ がオーバーレイ、draft/ がバンピック、result/ がリザルト）
    bindings/     Rust から生成した TypeScript の型（手で編集しない）
  mock/           ゲームクライアントと LCU のモック
  docs/           LoL の API・データのリファレンス
assets/             素材（OBS 用のトランジション、リプレイの背景）と、それを作るスクリプト
.github/workflows/  CI・リリース・PR の試しビルド
.devcontainer/      開発用コンテナ（noVNC つき）とモック
```

## 配信で使う

1. アプリを起動し、「設定」タブの URL を OBS のブラウザソースに設定する（上の表）。
2. 「データ取得」を ON にする。Windows では「画面の読み取り」（OCR）と、必要なら「リプレイ録画」も ON にする。
3. バンピックを出すときは、配信 PC の League クライアントでカスタム試合に**観戦者として**参加する。

取れていないデータがあるときは、Control Panel 上部の「設定のヒント」に、直し方（`EnableReplayApi=1` を書く、X キーでゴールド表示に切り替えるなど）が出ます。一時的に読めないだけで出ないように、5 秒続いたときに出します（`src/components/SetupHints.tsx`）。

ゲーム側の設定（OCR とリプレイ録画のため）:

- ボーダーレスかウィンドウモードにする（排他フルスクリーンは黒く映ることがある）。
- 1920×1080、HUD の大きさは標準のまま。下部のスコアボードは表示したままにする（OBS ではオーバーレイの下に隠れる）。
- ミニマップは、オーバーレイ右下の枠（内側およそ 260×262px）に合う大きさにする。
- ゲームの言語を「設定」タブで選ぶ（日本語 / English）。Windows にその言語の OCR 機能が要る。

そのほか:

- 画像（Data Dragon）をネットから読むので、インターネットが要ります（フォントはアプリに入っています）。チャンピオンのアイコンとデフォルトスキンは起動時にまとめて保存し（初回は約 35MB）、ほかの画像も一度読んだら保存します（アプリのキャッシュフォルダの `ddragon/`。消しても取り直します）。
- LCU は Riot の非公式 API です。接続情報は League クライアントの `lockfile` から読みます（見つからないときは `LCU_LOCKFILE` で場所を指定）。
- 保存先はアプリのデータフォルダです（記録 `timeline.json`、リザルト `result.json`・`last-match.json`・`last-timeline.json`、録画 `replays/<試合の開始日時>/`、録画の設定 `replay-settings.json`、OBS の接続 `obs-settings.json`）。

## 開発

この節のコマンドとパスは `app/` からです。

```sh
cd app
yarn install
yarn mock                                                         # ターミナル 1：モック（:3999）
DEV_LOL_API_URL=http://localhost:3999/liveclientdata DEV_AUTO_TRACK=1 yarn tauri dev   # ターミナル 2
```

開発中の画面は Vite（:1420）から開きます：`/viewer.html`（オーバーレイ）、`/draft.html`（バンピック）、`/replay.html`（リプレイ）、`/result.html`（リザルト）。本物のゲームにつなぐときは `DEV_LOL_API_URL` を付けずに `yarn tauri dev` です。

### devcontainer

VS Code で開くと、開発用コンテナとモック（compose の `mock`）が起動し、`DEV_LOL_API_URL` は最初からモックを向いています。`cd /work/app && yarn tauri dev` だけで動きます。

- Control Panel：ホストのブラウザで `http://localhost:6080/vnc.html`（noVNC、パスワード `pass`）
- オーバーレイ：`http://localhost:1420/viewer.html`
- ホストの本物のゲームにつなぐ：`DEV_LOL_API_URL=https://host.docker.internal:2999/liveclientdata yarn tauri dev`
- compose のモックは `mock/server.mjs` などを書き換えても読み直しません。変えたらホスト側で `mock` コンテナを再起動するか、コンテナ内で `yarn mock` を起動し、`DEV_LOL_API_URL=http://localhost:3999/liveclientdata` を付けてアプリを起動します。

### モック

`mock/server.mjs` はシナリオ（`mock/db.json`）を時間どおりに再生します。時刻に達したイベントだけが返り、キル数・アイテム・ゴールドも時間とともに増えます。`db.json` を編集すると自動で読み直します。バンピック（`mock/lcu/draft.mjs`）も再生します。

```sh
MOCK_START=1450 MOCK_SPEED=10 yarn mock   # 24:10 から 10 倍速
MOCK_HIDE_EPIC_EVENTS=1 yarn mock         # ドラゴン・バロン・ヘラルドのイベントを流さない（本物の試合と同じ。手入力・OCR の確認用）
MOCK_SCENARIO=mock/scenarios/xxx.json yarn mock

yarn mock:time 25:00    # 時刻を移動（巻き戻しの確認にも）
yarn mock:speed 10      # 速さ（0 で一時停止）
yarn mock:reset         # 開始時刻に戻す
yarn mock:status
yarn mock:record        # 本物の試合（観戦・リプレイ可）を記録 → mock/scenarios/<timestamp>.json

yarn mock:obs           # OBS の代わり（:4455、パスワード mock）。シーンの切り替えを受けてログに出す

curl localhost:3999/mock/draft/reset         # バンピックを最初から
curl "localhost:3999/mock/draft/step?n=20"   # n 手目へ（20 でファイナライズ）
curl localhost:3999/mock/draft/lobby         # ロビーに戻った状態（待機画面）
```

試合が終わる（`GameEnd`）と、モックは試合履歴と時系列も 15 秒後から返します（ゲーム ID 4242）。

本物の API に無い値は、`db.json` のモック専用の項目で出しています：`totalGold`・`mockGoldPerMin`（累計ゴールド）、`shutdownGold`（賞金首）、`cooldownDemo`（スペル・アイテムのクールダウン）、`mockItemEverySec`（アイテムが増える間隔）。

### 環境変数

| 変数 | 用途 |
|---|---|
| `DEV_LOL_API_URL` | ゲームクライアントの接続先（モックなど） |
| `DEV_LCU_URL` | LCU の接続先（省略時は `DEV_LOL_API_URL` のモックの `/lcu`） |
| `DEV_AUTO_TRACK` | 起動時から「データ取得」を ON |
| `OBS_HOST` | OBS のある PC（既定 `127.0.0.1`。コンテナからホストの OBS につなぐなら `host.docker.internal`） |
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
- マージ前に配信 PC で試したいときは、PR に `build` ラベルを付けると Windows のインストーラー（`setup.exe` のみ）を作ります（Actions の成果物、リリースはしない。`.github/workflows/pr-build.yml`）。
- コード署名をしていないので、初回起動時に Windows の警告が出ます（「詳細情報」→「実行」で起動できます）。

## ライセンス

このリポジトリのコードは [MIT License](LICENSE) です。誰でも無料で使い・改変し・配布できます（著作権表示とライセンス文は残してください）。

- Windows 版に同梱している ffmpeg は GPL v3 です（別のプログラムとして実行するだけなので、アプリのコードは MIT のまま）。ライセンス文はインストール先の `licenses/` に入ります。
- ゲームの画像・データ（Data Dragon など）は Riot Games のもので、MIT の対象外です。このアプリは Riot Games の公認ではありません。
- 詳しくは [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) を見てください。

LOL TOURNEY UI isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
