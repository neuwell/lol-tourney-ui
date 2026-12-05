# League of Legends 開発リファレンス

このアプリ（Tauri + React）が試合ステータスを表示するために使う、LoL関連の開発情報をまとめたものです。
最終確認日: 2026-11-15

## 公式ドキュメント

| 内容 | URL |
|---|---|
| Riot Developer Portal（LoL ドキュメント） | https://developer.riotgames.com/docs/lol |
| League Client APIs（LCU）の方針 | https://developer.riotgames.com/league-client-apis.html |
| API リファレンス（Riot Web API 全般） | https://developer.riotgames.com/apis |
| ルート証明書（riotgames.pem） | https://static.developer.riotgames.com/docs/lol/riotgames.pem |
| Live Client Data のサンプル（全データ） | https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json |
| Live Client Data のサンプル（イベント） | https://static.developer.riotgames.com/docs/lol/liveclientdata_events.json |

## Game Client API（このアプリが使っている API）

- ベース URL: `https://127.0.0.1:2999`。試合中のみ、ローカル PC 上で HTTPS 配信される
- 証明書は Riot の自己署名証明書。`riotgames.pem` を信頼するか、検証を無効にする（現在のコードは `danger_accept_invalid_certs(true)`）
- スキーマ: `/swagger/v3/openapi.json`、`/swagger/v2/swagger.json`（試合中に `curl --insecure` で取得可能）
- 注意: ポートが 2999 から変わったというコミュニティ報告がある（Overwolf フォーラム）。接続できないときは最初にポートを確認する

### Live Client Data エンドポイント（`/liveclientdata/...`）

| パス | 内容 |
|---|---|
| `allgamedata` | 以下をすべてまとめたデータ |
| `activeplayer` / `activeplayername` / `activeplayerabilities` / `activeplayerrunes` | 自分（クライアントの操作者）の情報 |
| `playerlist` | 全プレイヤーの一覧。`team`（`ORDER`=青 / `CHAOS`=赤）と `scores.kills` を使用中（`repository/players.rs`） |
| `playerscores?riotId=` / `playersummonerspells?riotId=` / `playermainrunes?riotId=` / `playeritems?riotId=` | 指定したプレイヤーの情報 |
| `eventdata` | 試合中のイベント履歴 ← **使用中**（`repository/game_events.rs`） |
| `gamestats` | `gameMode`, `gameTime`, `mapName`, `mapNumber`, `mapTerrain` ← **使用中**（`repository/stats.rs`）。`mapTerrain` は最初 `Default` で、2 体目のドラゴン討伐でマップが変化するとソウルの属性（`Infernal` / `Ocean` / `Mountain` / `Cloud` / `Hextech` / `Chemtech`）になる、はず。**2026-11 のリプレイ観戦では、ヘクステックに変化した試合でも 40 分の時点で `Default` のままだった**。そのため属性は、`mapTerrain` が `Default` 以外ならそれ、`Default` なら OCR で読んだ 3 体目以降のドラゴンの属性から決める（`drake::rift_element`） |

### eventdata のイベント一覧（公式サンプルより）

すべてのイベントに `EventID` と `EventTime`（秒）がある。

| EventName | 追加フィールド |
|---|---|
| GameStart, MinionsSpawning | なし |
| FirstBrick | KillerName |
| TurretKilled | TurretKilled, KillerName, Assisters |
| InhibKilled | InhibKilled, KillerName, Assisters |
| DragonKill | DragonType, Stolen, KillerName, Assisters（※実際の試合では届かなかった） |
| HeraldKill | Stolen, KillerName, Assisters |
| BaronKill | Stolen, KillerName, Assisters（※実際の試合では届かなかった） |
| ChampionKill | VictimName, KillerName, Assisters |
| Multikill | KillerName, KillStreak |
| Ace | Acer, AcingTeam |

- `Stolen` は文字列の `"True"` / `"False"` で、bool ではない
- ヴォイドグラブ（Grub）のイベント名は公式サンプルに載っていない（コミュニティでは `HordeKill` と言われているが未確認）。`playerlist` のスコアにも含まれないので、グラブ数はオーバーレイで仮の値のまま。実際の試合を `yarn mock:record` で記録して確認すること
- チームのゴールド合計も API からは取れない（`activeplayer` は操作者本人の分だけ）。オーバーレイでは仮の値のまま。観戦画面からの OCR で取る予定

### アイテムのスロット（`usecase/roster.rs`）

- `playerlist` の `items[].slot`: 0〜5 がインベントリ、6 がトリンケット（ワード・レンズなど。1 つしか持てない）
- 2026 年のロールクエスト（パッチ 26.1）で「Role Quest スロット」ができた。公式パッチノートによると、使うのは次の 2 ロールだけ
  - Bot（ADC）: ブーツが Role Quest スロットに移り、実質 7 枠目のアイテム枠になる
  - Support: クエスト達成後、コントロールワードを最大 2 個まで Role Quest スロットに入れられる
  - Mid の報酬はブーツの無料アップグレード（Tier 2 → 3）で、専用スロットではない
- Role Quest スロットが API で何番の `slot` になるかは公開されていない。**7 番と仮定している**（`QUEST_SLOT`）。実際の試合を `yarn mock:record` で記録して確認すること
- 重ねて持てるアイテム（コントロールワードなど）は `count` に個数が入る。消耗品かどうかは `consumable`（ポーション、コントロールワードは true）
- **トリンケットの残り回数（チャージ）は API にない**。ステルスワードの `count` は、回数に関係なく常に 1（2026-11 のリプレイ、40 分時点で 4 人とも 1）。オーバーレイは消耗品だけ個数を出し（1 個でも出す）、トリンケットには数字を出さない
- **アイテムの `price` は総額ではない**。素材から完成させる最後の合成費で、Data Dragon の `gold.base` と同じ（例: ブラッククリーバー 225、総額は 3000）。ITEM GOLD は、オーバーレイが Data Dragon の `item.json` の `gold.total` から計算する（`useItemCosts` / `itemGold`）。読み込むまでは「—」
- **クールダウンは API にない**。サモナースペル（`summonerSpells`）は名前と説明だけ、アイテムにもクールダウンの項目はない。スキル（`activeplayerabilities`）は操作者本人の分だけで、これもクールダウンは入らない。アプリ側には `cooldown: { remaining, total }` の入れ物だけ用意してあり（`Cooldown`）、今はモックのテストデータだけが値を入れる
- **ゴールド（所持・累計）とシャットダウンゴールド（賞金首）も API にない**。`playerlist` にも `eventdata` にも項目がない。観戦画面下部のスコアボードから OCR で読む（下の「スコアボードの読み取り」）。アプリ側は `Player::total_gold` / `shutdown_gold`（JSON では `totalGold` / `shutdownGold`、モックのデモ用）と `PlayerView::total_gold` / `shutdown_gold`。スコアボードを読めていればその値、読めていなければ `playerlist` の値（本物の試合では無い）を使う

### インヒビターとネクサスタワー（`usecase/base.rs`）

- 建物の名前は、今のゲーム（2026-11 のリプレイで確認）では `Turret_TChaos_L2_P3_2521511112_0` / `Inhib_TOrder_L1_P1_2786523670_0` の形
  - `TOrder` が青（ORDER）、`TChaos` が赤（CHAOS）
  - レーンは `L2` トップ、`L1` ミッド、`L0` ボット（倒したプレイヤーのロールで確認）
  - 位置は `P3` 外側、`P2` 内側、`P1` インヒビター前のタワー（インヒビター自体も `P1`）、ミッドの `P4` / `P5` がネクサスタワー
  - 末尾の数字は建物ごとの ID
- 古い資料の形（`Barracks_T1_L1`、`Turret_T1_C_01_A`。`T1` 青 / `T2` 赤、`L` トップ / `C` ミッド / `R` ボット、`C_01` / `C_02` がネクサスタワー）も読める
- タワーを壊したのがミニオンでも（`KillerName` が `Minion_T100…` など）、タワーの名前から持ち主が分かるので、タワー数に数えられる
- インヒビターが戻ると `InhibRespawned` が届く（リプレイでは破壊のちょうど 300 秒後）。今は使わず、時間で計算している
- 復活: インヒビターは 5 分（公式 wiki）。ネクサスタワーは 3 分（公式 wiki の記載。パッチ 26.01 の履歴は「X 秒後に復活」と値が抜けているので、違っていたら `NEXUS_TURRET_RESPAWN_SECS` を直す）

### チームごとの集計（`usecase/scoreboard.rs`）

API にはチーム単位の数字がないので、自前で集計している。

- キル: `playerlist` の `scores.kills` をチームごとに合計
- タワー: `TurretKilled` のタワー名で判定。`_T1_` は青チームのタワー（＝赤の得点）、`_T2_` は赤チームのタワー（＝青の得点）。ミニオンが壊しても数える
  - タワー名で判定できないときは、イベントの `KillerName` を `playerlist` の `riotIdGameName` / `riotId` / `summonerName` / `championName` と照らし合わせてチームを判定（`#タグ` の有無は無視）。一致しない名前は数えない
- ソウルの属性は `gamestats.mapTerrain` から分かるはずだが、当てにならない（上記）。どちらのチームが何体取ったかは分からない
- 2026-11 のリプレイ観戦（40 分の試合）では、ドラゴン・バロン・ヘラルド・グラブのイベントが 1 件も届かなかった。これらはアナウンスの OCR で読む
- バロン（`usecase/barons.rs`）: 実際の試合では `BaronKill` が届かない（2026-11 に確認）ため、ドラゴンと同じく、届けばイベント、届かなければ Control Panel の手動入力で獲得を記録する。バロンのタイマーもこれから計算する。バロンの数の表示は OCR 待ち
- バフ（`usecase/buffs.rs`）: バロンバフ 180 秒、エルダーバフ 150 秒（エルダーは要確認）。最後の獲得から計算する。死んだ選手はバフを失うが、表示はチーム単位の残り時間
- ドラゴン（`usecase/dragons.rs`）: `DragonKill` が届けばそれを使い（倒したプレイヤーからチームを判定、`DragonType` を mapTerrain と同じ属性名に変換）、アプリが自分で記録したもの（アナウンスの OCR、Control Panel の手動入力。`usecase/timeline.rs`）と合わせる。同じチームで 30 秒以内のものは同じ獲得とみなし、API の方を使う。バロン・ヘラルドも同じ。属性ドラゴン 4 体目でソウル確定。手動の場合、1・2 体目は属性不明、3 体目以降はマップの属性、ソウル確定後はエルダー。次の出現時刻も、この獲得記録から計算する
- アプリが自分で記録したもの（`usecase/timeline.rs`）: アプリのデータフォルダの `timeline.json` に保存し、再起動しても読み戻す。消すのはゲームが始まったときだけ（API につながっていなかった状態から、ゲーム内時刻 90 秒未満で `GameStart` イベントが届いたとき）。選手一覧の変化や時刻の巻き戻しでは消さない（以前は消していたが、リプレイのシーク中に時刻が一瞬 0 になる・手前のキーフレームを経由する・チャンピオン名が一瞬欠けるなどで、関係ない記録まで消えた）。観戦やリプレイを巻き戻すと、その時刻（＋3 秒）より後の記録は表示に使わないだけで残し、時間が進むとまた表示する。巻き戻し後にバナーを読み直したときは、同じ種類・同じチームで 30 秒以内のものを同じ獲得とみなして二重に記録しない（API のイベントも、その時刻の 3 秒後より後のものは使わない）

### アナウンスの読み取り（OCR、`src-tauri/src/ocr/`）

API で取れないオブジェクト（ドラゴン・バロン・ヘラルド・グラブ）を、ゲーム画面中央のアナウンスから読む

- 文言（英語クライアント）: `<Blue|Red> team has slain the Voidgrubs!` / `... has defeated the Rift Herald!` / `... has slain Baron Nashor!` / `... has slain the Elder Dragon!` / `... has slain the <Infernal|Ocean|Mountain|Cloud|Hextech|Chemtech> Drake!`
- 文言（日本語クライアント、ゲームの文字列テーブル `game_announcement_onkill*_blue/_red` より）: `<ブルー|レッド>チームがヴォイドグラブを倒しました！` / `…がリフトヘラルドを倒しました！` / `…がバロンナッシャーを討ち取りました！`（バロンだけ「討ち取りました」） / `…がエルダードラゴンを倒しました！` / `…が<インファーナル|オーシャン|マウンテン|クラウド|へクステック|ケミテック>ドレイクを倒しました！`（属性ドラゴンは「ドレイク」。へクステックの「へ」はひらがなで、照合ではカタカナの「ヘ」と同じに扱う）
- 文字列テーブルは CommunityDragon の `game/ja_jp/data/menu/en_us/lol.stringtable.json` で確認した（2026-11）
- 読む範囲: ゲームウィンドウのクライアント領域の左 30%〜70%、上 18%〜27%（`BANNER`）。1 秒に 4 回、この範囲だけを GDI で画面からコピーする（Windows 専用、`ocr/windows.rs`）
- OCR は Windows 標準の `Windows.Media.Ocr`。範囲内にバナーの文字色（明るいベージュ）が 4% 以上あるときだけ実行する（サンプルではバナー 6.4〜8.0%、バナーなし 3.0% 以下）
- 読んだ文字は、言語ごとの文言の表と、編集距離（部分一致）で照合する（`ocr/announcement.rs`）。同じアナウンスは 15 秒以内なら 1 回として数える
- グラブ: アナウンスは 3 体まとめて 1 回なので、1 回でそのチームに、相手の数を除いた残り（ふつうは 3 体）を入れる。数はチームごとに持ち、Control Panel の − / + でも直せる。2 チームの合計は 3 体まで（`camps::GrubCounts`）

### スコアボードの読み取り（OCR、`ocr/scoreboard.rs`, `ocr/sheet.rs`, `usecase/gold.rs`）

観戦画面下部のスコアボードから、各プレイヤーの累計ゴールドとシャットダウンゴールドを読む（Windows 専用、OCR を ON にすると 1 秒に 1 回）

- サンプル: `ocr-samples/gold-meta.png`（1920x1080）。スコアボードはおよそ x 605〜1325、y 850〜1075。各チーム 5 行、行の間隔 44px、文字の高さ 12〜13px
- 各行の内容（内側から）: CS、K/D/A、`所持(累計)` ゴールド（例 `1193(16242)`）、ワード数。K/D/A の上に、シャットダウンがあるときだけコインのアイコンと `200G` が出る
- 5 人の累計の合計は、画面上部のチームゴールド（例 81.0k）と一致する（サンプルで確認）
- 読む範囲は 1920x1080 の画面に合わせて固定（`ocr::scoreboard::field_region`）。解像度や HUD のスケールを変えると合わなくなる
- 読み方: スコアボード全体を 1 回取り込み、チームごとに 15 か所（5 行 × 累計ゴールド・CS・シャットダウン）を切り出す。それぞれを白地に黒の文字に直して 3 倍に拡大し、縦に並べた 1 枚の画像（シート）にして、OCR を 1 回だけかける（1 秒に 2 回）。読めた行は、シートの縦の位置でどの欄かを決める。シートの高さは 1350px で、Windows OCR の上限 2600px に収まる
- 文字の明るさは場面で変わる（サンプルは勝利画面で、灰色の数字が明るさ 100 前後、背景が 10 前後）ので、欄ごとに背景（中央値）と文字（最大値）から白黒の境目を決める。差が 30 未満の欄は空として白にする
- OCR のエンジンは Control Panel で選んだ言語のもの（デフォルトは日本語）。使える言語は PC の Windows に入っている OCR の言語パックで決まるため。日本語のエンジンは全角（`１１９３（１６２４２）`）で返すことがあるので、半角に直してから解釈する
- 調整用のデバッグ保存: Control Panel の「設定」タブの「デバッグ保存」を ON にすると、アプリのデータフォルダーの `ocr-debug` に、取り込んだ画像（`scoreboard.bmp`）、シート（`sheet-blue.bmp` / `sheet-red.bmp`）、読んだ文字と解釈（`scoreboard.txt`）を毎回上書きで保存する。30 回に 1 回は番号付きでも残す（最大 120 回分）
- スクリーンショットで座標を確かめる: 1920x1080 の BMP を用意して `SCOREBOARD_SAMPLE=shot.bmp SCOREBOARD_OUT=出力先 cargo test sample_sheets -- --ignored`（`src-tauri` で実行）。OCR はかけず、切り出しとシートだけを出力する
- 読んだ文字の扱い: よくある誤読（O→0、l→1 など）を直してから解釈する。シャットダウンは 50〜3000G の範囲だけ
- 読むのは、累計ゴールド、CS、K/D/A の上のシャットダウン。K/D/A は API から取れるので読まない
- CS は、シートに同じ画像を間を空けて 2 回並べてから OCR にかけ、最初の数字を使う（`5   5` → 5）。Windows の OCR は 1 行ずつ文字を探すため、1 文字だけの行（CS が 0〜9 のとき）を見落としやすいから（2026-11 に配信 PC で、1 桁の CS が読めなかった）
- CS は表示に使う（スタッツ表、詳細カード）。画面の CS は正確だが、API の CS は観戦中の選手以外は遅れることがある（10 刻みでしか増えないという報告がある。未確認）。読めた CS を使い、読めるまでは API の値。行と選手の対応には使わない
- 累計ゴールドは、`所持(累計)` の括弧の中だけを OCR にかける（`ocr::sheet::inside_parentheses`）。括弧は数字の下端より下まで伸びている（配信 PC の取り込みで 2px）ので、その文字を括弧とみなして、間だけを切り出す。日本語のエンジンは `(1` を「い」と読んで、括弧と 1 をまとめて落とすため（`423(168)` → `423い68`。2026-11 に配信 PC で確認）。括弧が見つからないときは欄全体を読み、`(` の後ろを累計とする（「い」は `(1` に戻してから）
- 行とプレイヤーの対応は、行の順番（TOP〜SUP。API のレーン順と同じ）だけで決める
- 累計ゴールドと CS は減らないので、前の値より小さく読めたときは読み違いとみなして、前の値のままにする（急に増えたときはそのまま使う）。ただし、前に読んだときよりゲーム内時刻が戻っていれば（リプレイの巻き戻し）、小さい値もそのまま使う。時刻は、その時点で最後に API から取ったゲーム内時刻。読み違いで捨てた読み取りの時刻も覚えておく
- 読めなかった行は前の値のまま（累計ゴールドも CS も）
- シャットダウンは、賞金首がいるときだけ表示される。読めた額はすぐに使い、何もない・読めないときは「なし」とする
- チームゴールドは、5 人の累計がそろったときは累計の合計。そろわないときは、オーバーレイが 5 人それぞれのゴールド（累計が読めていれば累計、なければアイテムの価格）を足して表示する
- 選手のゴールド（詳細カード、スタッツ表のレーンの差）は、累計が読めていれば累計、なければアイテムの価格

### 試合終了と勝敗

- ネクサス破壊のイベントはない（公式のイベントのサンプルにもない）
- `GameEnd` イベント（`Result`: `"Win"` / `"Lose"`）はコミュニティの資料にあるが、公式サンプルにはない。`Result` は操作者本人から見た勝敗なので、観戦中はどちらのチームが勝ったか分からない。2026-11 のリプレイ観戦では、赤が勝った試合で `"Win"` が届いた。勝者は、`GameEnd` の直前にネクサスタワーを壊されたチームの相手として判定できる
- 勝敗を出すなら、配信では Control Panel から手動で入力するのが確実

### Replay API

- `game.cfg` の `[General]` に `EnableReplayApi=1` を設定すると使える
- `/replay/game`, `/replay/playback`, `/replay/render`, `/replay/recording`, `/replay/sequence`（GET/POST）
- 観戦画面やリプレイのカメラ操作に使える。配信用 UI に応用できる

## Data Dragon（静的アセット: 画像・チャンピオンデータ）

- バージョン一覧: https://ddragon.leagueoflegends.com/api/versions.json （先頭が最新）
- データ: `https://ddragon.leagueoflegends.com/cdn/{ver}/data/{lang}/champion.json`（`item.json`, `summoner.json`, `profileicon.json` も同じ形式）。`lang` は日本語なら `ja_JP`
- 画像:
  - `cdn/{ver}/img/champion/{Name}.png`
  - `cdn/img/champion/splash/{Name}_0.jpg`
  - `cdn/img/champion/centered/{Name}_0.jpg`（1280×720。顔が中央に来るように切られたスプラッシュアートで、クライアントのチャンピオンセレクトの背景と同じ。メイヘムの画面のカードに使う。一部のスキンには無く、403 が返る）
  - `cdn/{ver}/img/item/{id}.png`
  - `cdn/{ver}/img/spell/{key}.png`
- オーバーレイの画像は、アプリのサーバーの `/ddragon/...`（Data Dragon の `/cdn/...` と同じパス）から読む。サーバーはディスクに保存したものを返し、なければ取得する（`src-tauri/src/images.rs`）
- パスは大文字・小文字を区別し、ない画像には 404 ではなく 403 が返る
- 全データの一括ダウンロード: `cdn/dragontail-{ver}.tgz`
- 言語一覧: https://ddragon.leagueoflegends.com/cdn/languages.json
- ドラゴンやオブジェクトの画像・アイコンは Data Dragon に含まれていない。このリポジトリでは、オブジェクト（タワー・ゴールド・グラブ・ヘラルド・バロン、ドラゴン 7 属性と属性不明）はすべて自作の SVG（`src/components/overlay/icons.tsx`）で描いている。エピックモンスター（ドラゴンの属性不明・7 属性、ヴォイドグラブ、リフトヘラルド、バロン）は 2026 年のゲーム内アイコン（ミニマップ・スコアボード）の形に似せた塗りのシルエットで、それ以外（タワー・インヒビター・ゴールド・キル）は線画。全種類はコントロールパネルの一番下「アイコン一覧」で確認できる
- Riot の画像はリポジトリにコミットしない。チャンピオン・スキン・アイテム・スペル・ルーンは、公式の Data Dragon から実行時に読み込む（Riot の「Legal Jibber Jabber」のライセンスは使用・表示が対象で、ファイルの再配布については明記がないため）。CommunityDragon（非公式）は URL 参照・コピーの可否が明記されておらず、パスも変わるので使わない

## その他の API

- **LCU（League Client API）**: ロビーやチャンピオンセレクトなど、クライアント側の情報を扱う。**非公式サポート**のため、仕様変更の通知も保証もない。接続情報はクライアントの `lockfile`（ポートとパスワード）から取得する

### ARAM: メイヘムのチャンピオンセレクト（`usecase/draft.rs`、`mock/lcu/mayhem.mjs`）

2026-12-04 に、カスタムのメイヘムへ選手として 1 人で入って `/lol-champ-select/v1/session` を記録した結果と、同じ日にクライアント（パッチ 16.23）の資料で確かめたこと。資料は、LCU の型定義（`/help?format=Full`）、キューの設定（`/lol-game-queues/v1/queues/3270`、`/lol-game-queues/v1/custom`、`/lol-spectator/v1/spectate/config`）、クライアントのチャンピオンセレクトのコード（CommunityDragon の `plugins/rcp-fe-lol-champ-select/global/default/rcp-fe-lol-champ-select.js`）

- ロビー（`/lol-lobby/v2/lobby`）: `gameConfig.gameMode` は `KIWI`、`queueId` は 3270、`mapId` は 12、`customMutatorName` は `AllRandomPickStrategy`。セッションにも `queueId: 3270` が入る
- 観戦: キュー 3270 は `spectatorEnabled: true`、`maxLobbySpectatorCount: 4`（選手 10 人と合わせて `maximumParticipantListSize: 14`）。観戦できるキューの一覧（`spectatableQueues`）にも 3270 がある。観戦の可否はロビーの設定（`customSpectatorPolicy`: `NotAllowed` / `LobbyAllowed` / `FriendsAllowed` / `AllAllowed`）で決まる。記録したロビーは `NotAllowed` だった
- 流れ: `BAN_PICK`（15 秒）→ `FINALIZATION`（30 秒）→ `GAME_STARTING`（1 秒足らず）→ セッションが 404 になり、gameflow は `InProgress`
- `BAN_PICK`: 選手 1 人につき `pick` のアクションが 1 つ、全員が同じ 1 ターンに入る（`hasSimultaneousPicks: true`、`allowSubsetChampionPicks: true`）。配られたカードから 1 体を選ぶ方式で、カードは本人にだけ `/lol-lobby-team-builder/champ-select/v1/subset-champion-list` で見える。カードは通常 2 枚で、3 枚あるときは 3 枚目が「祝福」（持っているチャンピオンが多いほど出やすい追加のカード）。記録した選手には 3 枚配られた
- カードを選ぶ: クライアントはカードのクリックで、自分のアクションへ `PATCH /lol-champ-select/v1/session/actions/{id}` を `{ championId, completed: true }` で送る。押した時点でピックが決まる。記録では、アクションの `championId` はフェーズが終わるまで 0 のままで、終わりにカードのうちの 1 体が入った（カードを押さずに時間切れになった場合の動きと考えられる）
- ベンチ: `benchChampions`（`{ championId, isPriority }` の配列）。クライアントのベンチは 10 枠（`CHAMPION_BENCH_SIZE`）で、メイヘムでは `BAN_PICK` の間から表示する（`allowSubsetChampionPicks` のとき）。`BAN_PICK` の間にベンチにあるチャンピオンは、自分のカードでなければ「まもなく解放」の表示で、交換はまだできない。記録では、時間切れのあと `FINALIZATION` に入った時点で、選ばなかった 2 体がベンチに入った
- `FINALIZATION`: アクションが `completed` になる。ベンチと交換すると、メンバーの `championId` とアクションの `championId` の両方が変わり、手放したチャンピオンがベンチに入る
- 観戦者のセッション: 型には `isSpectating` があり、クライアントは観戦のとき `team: 1`（ブルー）を左に置く。`benchChampions` はセッションに 1 つだけで、チームごとの項目は無い。観戦者にどちらのチームのベンチが届くか（または空か）は未確認。モックはブルー側のベンチが届く前提
- バンは無い（`bans.numBans: 0`）。`assignedPosition` は空。`rerollsRemaining` は 0。`selectedSkinId` は `<championId><3 桁のスキン番号>` で、交換の直後は前に使ったスキンが入ることがある
- 試合中の Live Client Data では `gameStats.gameMode` が `KIWI`。選んだオーグメントは `allgamedata` のどこにも入らない（選手として 1 回選んだ前後で確認。スキーマ `/swagger/v3/openapi.json` にも項目が無い）。LCU の試合履歴（`/lol-match-history/v1/games/{gameId}`）の `participants[].stats` には `playerAugment1`〜`playerAugment6` がある。記録した試合は人数不足で中断になり、すべて 0 だった（最後まで行った試合で値が入るかは未確認）
- **Tournament API v5**: `/lol/tournament/v5/providers` → tournament を作成 → トーナメントコードを発行（1回の呼び出しで最大1000件）。結果はコールバック URL に POST で届く。コードは1試合につき1つ使う
- **Riot Web API**（match-v5, summoner-v4 など）: API キーが必要。レート制限がある

## このリポジトリ固有のメモ

- 環境変数 `DEV_LOL_API_URL` を設定すると、API の接続先（`https://127.0.0.1:2999/liveclientdata` の部分）を差し替えられる
- `yarn mock`（`mock/server.mjs`）で、`mock/db.json` などのシナリオを時間経過つきで再生するモックが起動する。`yarn mock:record` で本物の試合をシナリオとして記録できる。使い方は README を参照
- オブジェクトのタイミングはハードコードしている（`usecase/baron.rs`, `usecase/drake.rs`）
  - Grub: 8:00 に出現（ヴォイドグラブは 1 試合で計 3 体。両チームの獲得数の合計は最大 3）
  - Herald: 15:00 に出現し、取られなければ 19:45 に消える
  - 左上のタイマーは、グラブ → ヘラルド → バロンの順に進む。OCR でグラブ・ヘラルドの討伐を読めたらすぐ次へ、読めないときは時刻（ヘラルドの出現、ヘラルドの消滅）で次へ
  - Baron: 初回 20:00、以降は討伐から 6 分後に湧く
  - Dragon: 初回 5:00、以降は討伐から 5 分後に湧く。ソウルが決まったあとはエルダーで、ソウルのドラゴンまたは前のエルダーの討伐から 6 分後
  - パッチで変わるので、パッチノートで確認すること
  - パッチ 26.1（2026 年 1 月）でアタカンが削除され、バロンの初回出現が 25:00 から 20:00 に戻った。同じパッチで Feats of Strength と Blood Roses も削除されている（https://www.leagueoflegends.com/en-us/news/game-updates/patch-26-1-notes/）
- パッチノート: https://www.leagueoflegends.com/ja-jp/news/tags/patch-notes/

## コミュニティ資料

- Overwolf の LoL ゲームイベント: https://dev.overwolf.com/ow-native/live-game-data-gep/supported-games/league-of-legends
- Rust クレート `lol-game-client-api`: https://docs.rs/lol-game-client-api
