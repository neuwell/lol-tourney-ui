import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { getVersion } from "@tauri-apps/api/app";
import appIcon from "../../src-tauri/icons/icon.svg";
import type { ViewerInfo } from "../bindings/ViewerInfo";
import { useViewState } from "../hooks/useViewState";
import { formatTime } from "../lib/time";
import type { Objective } from "../bindings/Objective";
import type { DragonTake } from "../bindings/DragonTake";
import { BAD, card, type Side, code, faint, field, GOOD, grey, Hint, Line, muted, sectionTitle, sideButton, sideText, Toggle, WARN } from "./panel";
import SetupHints from "./SetupHints";
import ChampionPicker from "./ChampionPicker";
import { obsConnection, ObsSceneCard, ObsSettingsCard } from "./ObsPanel";
import ReplayPanel, { RECORDER_STATE, RecordSettingsCard } from "./ReplayPanel";
import { useObsState } from "../hooks/useObsState";
import { useReplayState } from "../hooks/useReplayState";
import { BaronIcon, ElementIcon, elementHex, GoldIcon, GrubIcon, HeraldIcon, InhibitorIcon, KillsIcon, TowerIcon } from "./overlay/icons";

/*
 * The Control Panel, dark and wide (two columns side by side). Above the
 * tabs (under the app's name), always on screen: the switches turned on before a game
 * (getting the game data, reading the screen, recording for replays, the
 * spectator UI, OBS), and
 * what to do when some data isn't coming in (SetupHints.tsx).
 * Then three tabs:
 * - 設定: set up before a game: team names, the overlay, the screen reading,
 *   the URLs for OBS, the connection to OBS (ObsPanel.tsx), the recording's
 *   quality.
 * - 操作 (shown first): what is done during a game: switching OBS's scenes
 *   (ObsPanel.tsx), the spectator screen
 *   (picking a champion, ChampionPicker.tsx; clean screen, zoom and camera
 *   shots, through the game's Replay API) and
 *   replays (saving the last seconds and what the replay scene plays,
 *   ReplayPanel.tsx).
 * - 手動調整: fixing what the app got wrong: objective counts (when OCR
 *   missed or misread) and the result scene's winner.
 * - ログ・アイコン: what the screen reading has picked up, the event log and
 *   every overlay icon, for checking.
 *
 * Every control keeps its size whatever it shows (ON/OFF, "コピーしました",
 * a status message, an empty history), so nothing shifts when a button is
 * pressed or the state changes: buttons have fixed widths and one height,
 * and every status line is always there, with "—" when there is nothing.
 */

/** Camera shots only after this far into the game (src-tauri usecase/spectator.rs). */
const SHOT_AFTER_SECS = 10;

type Tab = "settings" | "control" | "adjust" | "logs";

const TABS: { id: Tab; label: string }[] = [
  { id: "settings", label: "設定" },
  { id: "control", label: "操作" },
  { id: "adjust", label: "手動調整" },
  { id: "logs", label: "ログ・アイコン" },
];

/** Each tab's content: two columns side by side. */
const columns = "grid grid-cols-2 gap-3 items-start";
const column = "space-y-3 min-w-0";

const OCR_STATE: Record<string, { label: string; className: string }> = {
  off: { label: "停止中", className: muted },
  running: { label: "読み取り中", className: GOOD },
  "no-window": { label: "ゲームのウィンドウが見つかりません", className: WARN },
  unsupported: { label: "この環境では使えません", className: muted },
  error: { label: "エラー", className: BAD },
};

/** The 自動 choice of the result's winner: the client's record, else the nexus turrets at the end. */
const autoWinnerLabel = (side: "blue" | "red" | null) => (side ? `自動（${side === "blue" ? "Blue" : "Red"}）` : "自動（不明）");

const objectiveLabel = (objective: Objective) =>
  objective.kind === "Dragon"
    ? `${objective.element} ドラゴン`
    : { Voidgrubs: "ヴォイドグラブ", RiftHerald: "リフトヘラルド", Baron: "バロン", Elder: "エルダードラゴン" }[objective.kind];

// Same as DEFAULT_OVERLAY_BACKGROUND in src-tauri/src/state.rs (deep dark grey).
const DEFAULT_OVERLAY_BACKGROUND = "#1c1d22";
const GRUBS_PER_GAME = 3;

/**
 * One of the two switches pressed at the start of a broadcast: large, its
 * name and ON/OFF on top, what it is doing underneath.
 */
const StartSwitch: React.FC<{
  on: boolean;
  onClick: () => void;
  title: string;
  hint: string;
  status: { text: string; className: string; title?: string };
}> = ({ on, onClick, title, hint, status }) => (
  <button
    onClick={onClick}
    aria-pressed={on}
    className={`min-w-0 text-left rounded-lg border px-2.5 min-[1250px]:px-3 py-3 transition-colors ${
      on ? "border-emerald-500/70 bg-emerald-500/10 hover:bg-emerald-500/15" : "border-[#343845] bg-[#121318] hover:bg-[#191b21]"
    }`}
  >
    <div className="flex items-center gap-2">
      {/* No room for the dot in the narrowest windows; the ON/OFF says the same. */}
      <span className={`hidden min-[1250px]:block w-2.5 h-2.5 rounded-full shrink-0 ${on ? "bg-emerald-400 shadow-[0_0_8px_#34d399]" : "bg-[#4a4f5c]"}`} />
      <span className="min-w-0 truncate text-[13px] min-[1250px]:text-[15px] font-bold text-[#e6e8ee]">{title}</span>
      <Hint align="right">{hint}</Hint>
      <span
        className={`ml-auto w-10 shrink-0 text-center rounded text-xs font-bold py-0.5 ${on ? "bg-emerald-600 text-white" : "bg-[#2a2d36] text-[#8b90a0]"}`}
      >
        {on ? "ON" : "OFF"}
      </span>
    </div>
    <Line className={`mt-1.5 ${status.className}`} title={status.title ?? status.text}>
      {status.text}
    </Line>
  </button>
);

const GameStatus: React.FC = () => {
  const state = useViewState();
  const replay = useReplayState();
  const obs = useObsState();
  const [tab, setTab] = useState<Tab>("control");
  const [viewer, setViewer] = useState<ViewerInfo>();
  const [blue, setBlue] = useState("");
  const [red, setRed] = useState("");
  const [copied, setCopied] = useState<string>();
  const [version, setVersion] = useState<string>();

  useEffect(() => {
    invoke<ViewerInfo>("viewer_info").then(setViewer).catch(console.error);
    // The app's version (tauri.conf.json), so it always matches the build.
    getVersion().then(setVersion).catch(console.error);
  }, []);

  // Fill the inputs from the stored team names once the first state arrives,
  // and again when they change (the teams swap sides).
  const storedBlue = state?.teams.blue;
  const storedRed = state?.teams.red;
  useEffect(() => {
    if (storedBlue !== undefined) setBlue(storedBlue);
    if (storedRed !== undefined) setRed(storedRed);
  }, [storedBlue, storedRed]);

  const tracking = state?.tracking ?? false;
  const game = state?.game;
  const teamLabel = (side: Side) => (side === "blue" ? state?.teams.blue : state?.teams.red) || (side === "blue" ? "Blue" : "Red");
  const call = (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args).catch(console.error);

  const overlayBackground = state?.overlay_background ?? DEFAULT_OVERLAY_BACKGROUND;
  const showPlayerStats = state?.show_player_stats ?? true;
  const spectator = state?.spectator;
  const spectatorLine = spectator?.error
    ? { text: spectator.error, className: BAD }
    : spectator?.available
      ? { text: spectator.auto_ui ? "配信用の UI に保っています" : "観戦画面を操作できます", className: GOOD }
      : { text: "観戦画面に接続していません（観戦中のみ）", className: muted };
  const statusMode = spectator?.status_mode ?? "turns";
  // How the camera's champion was found: short, the row is narrow.
  const target = spectator?.target_source
    ? spectator.target_source === "selection"
      ? { text: "選択", title: "ゲームが選択している名前から特定しています" }
      : { text: "位置", title: "カメラに一番近いチャンピオンと推定しています" }
    : { text: "不明", title: "カメラの対象を特定できません" };
  const dragons = game?.dragons;
  const barons = game?.barons;
  const grubs = { blue: game?.scoreboard.blue.grubs ?? 0, red: game?.scoreboard.red.grubs ?? 0 };
  const ocr = state?.ocr;
  const ocrOn = ocr?.enabled ?? false;
  const ocrState = OCR_STATE[ocr?.state ?? "off"] ?? { label: ocr?.state ?? "", className: muted };
  const scoreboardRows = ocr?.scoreboard_rows ?? null;
  const debugDir = ocr?.debug_dir ?? null;

  const connection = !tracking
    ? { text: "取得を停止しています", className: muted }
    : state?.connected
      ? { text: `ゲームに接続中${game ? `（${formatTime(game.game_time)}）` : ""}`, className: GOOD }
      : { text: `ゲームに未接続: ${state?.last_error ?? "待機中"}`, className: BAD };
  const lcu = state?.lcu;
  const draftStatus = !tracking
    ? { text: "取得を停止しています", className: muted }
    : lcu?.in_champ_select
      ? { text: "チャンピオンセレクトを取得中", className: GOOD }
      : lcu?.connected
        ? { text: `League クライアントに接続中${state?.draft ? "（前回のバンピックを表示中）" : "（チャンピオンセレクト待ち）"}`, className: muted }
        : { text: `League クライアントに未接続: ${lcu?.error ?? "待機中"}`, className: BAD };
  const recorder = replay?.recorder;
  const recordingOn = recorder?.enabled ?? false;
  const recorderState = RECORDER_STATE[recorder?.state ?? "off"] ?? { label: recorder?.state ?? "", className: muted };
  const recorderLine = {
    text: `${recorderState.label}${recorder?.error ? `: ${recorder.error}` : ""}`,
    className: recorderState.className,
    // How it records, for when something is off: on hover only.
    title:
      recorder?.state === "recording"
        ? `${recorder.encoder ?? ""}・${recorder.capture ?? ""}・${recorder.audio ? "ゲームの音あり" : "音声なし"}・${recorder.buffered} 秒たまっています`
        : undefined,
  };
  const reading = { text: `${ocrState.label}${ocr?.error ? `: ${ocr.error}` : ""}`, className: ocrState.className };

  const series = state?.series ?? { best_of: 1, blue: 0, red: 0 };
  const winsNeeded = Math.floor(series.best_of / 2) + 1;
  const setSeries = (change: Partial<typeof series>) => call("set_series", { series: { ...series, ...change } });

  const applyTeams = (e: React.FormEvent) => {
    e.preventDefault();
    call("set_teams", { teams: { blue, red } });
  };

  const copyUrl = async (url: string) => {
    await navigator.clipboard.writeText(url);
    setCopied(url);
    setTimeout(() => setCopied(undefined), 1500);
  };
  const urlRow = (label: string, url: string) => (
    <div className="flex items-center gap-2 min-w-0">
      <span className={`w-24 shrink-0 text-xs ${muted}`}>{label}</span>
      <code className={`flex-1 min-w-0 h-8 leading-8 truncate ${code}`} title={url}>
        {url}
      </code>
      <button onClick={() => copyUrl(url)} className={`${grey} w-32`}>
        {copied === url ? "コピーしました" : "URL をコピー"}
      </button>
      <button onClick={() => openUrl(url)} className={`${grey} w-32`}>
        ブラウザで開く
      </button>
    </div>
  );

  return (
    <div className="min-h-screen bg-[#121318] text-sm text-[#e6e8ee]">
      <div className="max-w-[1600px] mx-auto px-4 pb-4 space-y-1">
        {/*
          * Fixed at the top above every tab: one thin line (the app's name,
          * champion select, the version), the switches turned on before a
          * game and the hints. Opaque, as the tabs scroll under it.
          */}
        <div className="sticky top-0 z-10 -mx-4 px-4 pt-1.5 pb-2 bg-[#121318]">
          <header className="flex items-center gap-1.5 h-5 mb-1 px-1 text-xs">
            <img src={appIcon} alt="" className="w-4 h-4 shrink-0" />
            <h1 className="shrink-0 font-bold tracking-wide">LOL TOURNEY UI</h1>
            <span className={`ml-4 shrink-0 ${muted}`}>バンピック:</span>
            <Line className={`flex-1 min-w-0 ${draftStatus.className}`} title={draftStatus.text}>
              {draftStatus.text}
            </Line>
            <span className={`w-14 shrink-0 text-right tabular-nums ${faint}`}>{version ? `v${version}` : ""}</span>
          </header>

          <section className={card}>
            <div className="grid grid-cols-5 gap-2">
              <StartSwitch
                on={tracking}
                onClick={() => call("set_tracking", { tracking: !tracking })}
                title="データ取得"
                hint="ゲームの観戦データを読み込み、オーバーレイに反映します"
                status={connection}
              />
              <StartSwitch
                on={ocrOn}
                onClick={() => call("set_ocr_enabled", { enabled: !ocrOn })}
                title="画面の読み取り"
                hint="アナウンスとスコアボードを OCR で読みます（Windows）"
                status={reading}
              />
              <StartSwitch
                on={recordingOn}
                onClick={() => call("set_replay_recording", { enabled: !recordingOn })}
                title="リプレイ録画"
                hint="直前の場面を保存できるように録り続けます（Windows）"
                status={recorderLine}
              />
              <StartSwitch
                on={spectator?.auto_ui ?? false}
                onClick={() => call("set_auto_ui", { on: !(spectator?.auto_ui ?? false) })}
                title="UI 自動設定"
                hint="観戦画面を配信用に：上のスコアバー・チャット・タイマーを消し、視界の広さを保ちます"
                status={spectatorLine}
              />
              <StartSwitch
                on={obs?.enabled ?? false}
                onClick={() => call("set_obs_enabled", { on: !(obs?.enabled ?? false) })}
                title="OBS 連携"
                hint="このアプリから OBS のシーンを切り替えます。ポートとパスワードは「設定」タブの「OBS 連携」で入れます"
                // Why it isn't connected is too long for here: the hints below say.
                status={obs?.enabled && obs.error ? { text: "未接続（下のヒントを確認）", className: BAD } : obsConnection(obs)}
              />
            </div>
            <SetupHints state={state} recorder={recorder} obs={obs} />
          </section>
        </div>

        {/* The tabs, under the switches. */}
        <nav className="mb-3 flex gap-1 p-1 rounded-lg bg-[#1b1d23] border border-[#2a2d36]" role="tablist">
          {TABS.map((t) => (
            <button
              key={t.id}
              role="tab"
              aria-selected={tab === t.id}
              onClick={() => setTab(t.id)}
              className={`flex-1 h-9 rounded-md text-sm font-semibold transition-colors ${
                tab === t.id ? "bg-[#2f3340] text-white shadow-[inset_0_-2px_0_#d9bd82]" : `${muted} hover:text-[#e6e8ee] hover:bg-[#23262e]`
              }`}
            >
              {t.label}
            </button>
          ))}
        </nav>

        {tab === "control" && (
          <div className={columns}>
            <div className={column}>
              {/* Picking by hand and the automatic status: the automatic one only runs while nobody is picked. */}
              <ChampionPicker state={state} viewerUrl={viewer?.url}>
                <div className="grid grid-cols-[6rem_1fr] items-center gap-x-2">
                  <span className={muted}>自動表示</span>
                  <div className="flex items-center gap-2 min-w-0">
                    <Toggle
                      on={spectator?.cycle_status ?? false}
                      onClick={() => call("set_cycle_status", { on: !(spectator?.cycle_status ?? false) })}
                      className="w-20 shrink-0"
                    />
                    {(
                      [
                        ["turns", "順番に表示"],
                        ["camera", "カメラの対象"],
                      ] as const
                    ).map(([mode, label]) => (
                      <button
                        key={mode}
                        onClick={() => call("set_status_mode", { mode })}
                        className={`${grey} w-28 ${statusMode === mode ? "ring-2 ring-[#d9bd82]" : ""}`}
                      >
                        {label}
                      </button>
                    ))}
                    <Hint>
                      「オート」の間（チャンピオンを選んでいないとき）、ゲームの左下にチャンピオンのステータスを自動で出します。上で選ぶと休み、「オートに戻す」で再開します。「順番に表示」は、カメラを動かさずに 6 秒ごとに切り替えます（Blue の TOP〜SUP、Red の TOP〜SUP の順）。「カメラの対象」は、オートカメラが映しているチャンピオンに合わせます。ON の間、オーバーレイ左下の詳細カードは消え、ゲームの操作パネルにはフタをし、ステータスのまわりに枠を付けます。クリーン画面の間は休み、詳細カードに戻ります
                    </Hint>
                    {statusMode === "camera" && spectator?.cycle_status && (
                      <Line className={`flex-1 min-w-0 text-xs ${spectator.target_source ? GOOD : WARN}`} title={target.title}>
                        {target.text}
                      </Line>
                    )}
                  </div>
                </div>
              </ChampionPicker>
              {/* 観戦画面の操作 (the game's Replay API) */}
              <section className={card}>
                <div className="flex items-baseline justify-between">
                  <h2 className={`${sectionTitle} flex items-center gap-1.5`}>観戦画面の操作<Hint>観戦中のゲームの Replay API で操作します。ゲームの Config\game.cfg の [General] に EnableReplayApi=1 が必要です。「ブルー出撃（テスト）」は、試合開始時にブルーサイドの選手が泉から出てくるところを、カメラが 4 秒かけて引きながら映すテスト用のカメラです。「ドラゴンピット周回」は、カメラが 22 秒かけてドラゴンピットのまわりを一周して見渡し、終わると普段のカメラに戻ります（動きはゲーム自身がなめらかに描きます）。カメラの演出中は、チャンピオンの選択とステータスの表示は休みます（チャンピオンを押すと演出は終わります）。ゲーム開始から 10 秒間は押せません（読み込み中に押すとゲームが固まることがあったため）</Hint></h2>
                  <Line className={`text-xs text-right ${spectatorLine.className}`} title={spectatorLine.text}>
                    {spectator?.available ? "接続中" : "未接続"}
                  </Line>
                </div>
                <div className="grid grid-cols-[6rem_1fr] items-center gap-x-2 gap-y-3">
                  <span className={muted}>クリーン画面</span>
                  <div className="flex items-center gap-2 min-w-0">
                    <Toggle
                      on={spectator?.clean_wanted ?? false}
                      onClick={() => call("set_clean_screen", { on: !(spectator?.clean_wanted ?? false) })}
                      labels={["ON", "OFF"]}
                      className="w-20"
                    />
                    <Hint>ゲームの UI をミニマップだけにし、1 秒後にオーバーレイ下部の成績表と左右のチャンピオン画像を下へ隠します（左端の詳細カードとミニマップの枠は残ります。OFF はそれらを先に戻し、1 秒後にゲームの UI を戻します）。スコアボードを消すので、その間 OCR は止まります</Hint>
                  </div>

                  <span className={muted}>視界の広さ</span>
                  <div className="flex items-center gap-2 min-w-0">
                    {(
                      [
                        ["tele", "望遠（30）"],
                        ["normal", "通常（50）"],
                        ["wide", "広角（60）"],
                        ["free", "自由"],
                      ] as const
                    ).map(([zoom, label]) => (
                      <button
                        key={zoom}
                        onClick={() => call("set_zoom", { zoom })}
                        className={`${grey} w-24 ${(spectator?.zoom || "normal") === zoom ? "ring-2 ring-[#d9bd82]" : ""}`}
                      >
                        {label}
                      </button>
                    ))}
                    <Hint>
                      視野の角度を、押したときに一度で変えます（ゲームの元の視野は 40）。UI 自動設定が ON の間は、選んだ広さを保ちます。「自由」はアプリが視野に触れず、観戦者の操作に任せます。ゲーム側で視野が変えられたときも、自動で「自由」になります
                    </Hint>
                  </div>

                  <span className={muted}>カメラ</span>
                  <div className="flex items-center gap-2 min-w-0">
                    {(
                      [
                        ["blue_spawn", "ブルー出撃（テスト）"],
                        ["dragon_pit", "ドラゴンピット周回"],
                        ["default", "通常に戻す"],
                      ] as const
                    ).map(([shot, label]) => (
                      <button
                        key={shot}
                        onClick={() => call("set_camera", { shot })}
                        // Not in the game's first 10 s (it once froze the game while loading).
                        disabled={shot !== "default" && (game?.game_time ?? 0) < SHOT_AFTER_SECS}
                        className={`${grey} px-2 whitespace-nowrap ${(spectator?.camera || "default") === shot ? "ring-2 ring-[#d9bd82]" : ""}`}
                      >
                        {label}
                      </button>
                    ))}
                  </div>
                </div>
              </section>

            </div>

            <div className={column}>
              <ObsSceneCard />
              <ReplayPanel />
            </div>
          </div>
        )}

        {tab === "settings" && (
          <div className={columns}>
            <div className={column}>
              {/* チーム名とシリーズ */}
              <section className={card}>
                <h2 className={`${sectionTitle} flex items-center gap-1.5`}>チーム・シリーズ<Hint>BO3 / BO5 では、勝ち数の印を試合中・バンピック・リザルトのチーム名のそばに出します（BO1 は何も出しません）。勝ち数は自動では増えないので、試合が終わったら足してください</Hint></h2>
                <form onSubmit={applyTeams} className="flex items-center gap-2">
                  <label className="flex-1 flex items-center gap-1.5 min-w-0">
                    <span className={`w-8 shrink-0 font-semibold ${sideText.blue}`}>Blue</span>
                    <input value={blue} onChange={(e) => setBlue(e.target.value)} className={`flex-1 min-w-0 ${field}`} />
                  </label>
                  <label className="flex-1 flex items-center gap-1.5 min-w-0">
                    <span className={`w-8 shrink-0 font-semibold ${sideText.red}`}>Red</span>
                    <input value={red} onChange={(e) => setRed(e.target.value)} className={`flex-1 min-w-0 ${field}`} />
                  </label>
                  <button type="submit" className={`${grey} w-20`}>
                    反映
                  </button>
                </form>
                <div className="mt-3 grid grid-cols-[6rem_1fr] items-center gap-x-2 gap-y-2">
                  <span className={muted}>試合形式</span>
                  <div className="flex items-center gap-2">
                    {[1, 3, 5].map((n) => (
                      <button
                        key={n}
                        onClick={() => setSeries({ best_of: n })}
                        className={`${grey} w-16 ${series.best_of === n ? "ring-2 ring-[#d9bd82]" : ""}`}
                      >
                        BO{n}
                      </button>
                    ))}
                  </div>

                  <span className={muted}>勝ち数</span>
                  <div className="flex items-center gap-2 [&>div]:mt-0">
                    {(["blue", "red"] as const).map((side) => (
                      <Stepper
                        key={side}
                        side={side}
                        label={teamLabel(side)}
                        value={series[side]}
                        disabled={series.best_of === 1}
                        canIncrease={series[side] < winsNeeded}
                        onChange={(count) => setSeries({ [side]: count })}
                      />
                    ))}
                    <button onClick={() => setSeries({ blue: 0, red: 0 })} disabled={!series.blue && !series.red} className={`${grey} w-24`}>
                      0 - 0 に戻す
                    </button>
                  </div>

                  <span className={muted}>サイド</span>
                  <div className="flex items-center gap-2">
                    <button onClick={() => call("swap_sides")} className={`${grey} w-44`}>
                      Blue ⇄ Red 入れ替え
                    </button>
                    <Hint>チーム名と勝ち数を一緒に入れ替えます。終わった試合のリザルト画面は、その試合のときのサイドのまま変わりません</Hint>
                  </div>
                </div>
              </section>

              {/* オーバーレイ */}
              <section className={card}>
                <h2 className={sectionTitle}>オーバーレイ</h2>
                <div className="flex items-center gap-2">
                  <span className={`w-24 shrink-0 ${muted}`}>スタッツ</span>
                  <Toggle
                    on={showPlayerStats}
                    onClick={() => call("set_show_player_stats", { show: !showPlayerStats })}
                    labels={["表示中", "非表示"]}
                    className="w-20"
                  />
                  <span className={`w-20 shrink-0 ml-6 ${muted}`}>背景色</span>
                  {/* A swatch of the current colour; the (invisible) native picker on top opens on click. */}
                  <label
                    className="relative block w-12 h-8 shrink-0 rounded border border-[#4a4f5c] cursor-pointer"
                    style={{ backgroundColor: overlayBackground }}
                  >
                    <input
                      type="color"
                      value={overlayBackground}
                      onChange={(e) => call("set_overlay_background", { colour: e.target.value })}
                      className="absolute inset-0 w-full h-full opacity-0 cursor-pointer"
                      aria-label="オーバーレイの背景色"
                    />
                  </label>
                  <code className={`w-16 shrink-0 ${muted}`}>{overlayBackground}</code>
                  <button
                    onClick={() => call("set_overlay_background", { colour: DEFAULT_OVERLAY_BACKGROUND })}
                    disabled={overlayBackground === DEFAULT_OVERLAY_BACKGROUND}
                    className={`${grey} w-32`}
                  >
                    デフォルトに戻す
                  </button>
                </div>
              </section>

              {/* 画面の読み取り */}
              <section className={card}>
                <h2 className={`${sectionTitle} flex items-center gap-1.5`}>画面の読み取り(OCR)<Hint>ゲーム画面中央のアナウンスを読み、ドラゴン・バロン・ヘラルド・グラブを記録します。下部のスコアボードからは、各選手の累計ゴールドとシャットダウンゴールドを読みます（1920×1080 のみ）。Windows 専用。ゲームはボーダーレスかウィンドウモードで表示してください</Hint></h2>
                <div className="grid grid-cols-[6rem_1fr] items-center gap-x-2 gap-y-2">
                  <span className={muted}>ゲームの言語</span>
                  <div className="flex items-center gap-3 min-w-0">
                    <select
                      value={ocr?.language ?? "japanese"}
                      onChange={(e) => call("set_ocr_language", { language: e.target.value })}
                      className={`w-32 ${field}`}
                    >
                      <option value="japanese">日本語</option>
                      <option value="english">English</option>
                    </select>
                    <Hint>Windows にその言語の OCR が入っている必要があります</Hint>
                  </div>

                  <span className={muted}>デバッグ保存</span>
                  <div className="flex items-center gap-2 min-w-0">
                    <Toggle on={debugDir !== null} onClick={() => call("set_ocr_debug", { enabled: debugDir === null })} labels={["保存中", "OFF"]} />
                    <Line className={`flex-1 min-w-0 ${muted}`} title={debugDir ?? undefined}>
                      {debugDir ? <code className={code}>{debugDir}</code> : "スコアボードの読み取り画像と結果をフォルダーに保存します"}
                    </Line>
                  </div>
                </div>
              </section>
            </div>

            <div className={column}>
              {/* OBS */}
              <section className={card}>
                <h2 className={`${sectionTitle} flex items-center gap-1.5`}>OBS のブラウザソース<Hint>幅 1920・高さ 1080 で追加してください。試合中の画面は背景が透過され、バンピックの画面は背景つきです。リプレイの画面は「シーンがアクティブになったときにブラウザを更新」を ON、「表示されていないときにソースをシャットダウン」を OFF にしてください（読み込むたびに、キューがあればキューを順に、なければ最新の保存動画を再生し、別のシーンに切り替えても最後まで再生します）</Hint></h2>
                {viewer?.url ? (
                  <div className="space-y-2">
                    {urlRow("試合中", viewer.url)}
                    {viewer.draft_url && urlRow("バンピック", viewer.draft_url)}
                    {viewer.replay_url && urlRow("リプレイ", viewer.replay_url)}
                    {viewer.result_url && urlRow("リザルト", viewer.result_url)}
                  </div>
                ) : (
                  <Line className={BAD}>Viewer サーバーを起動できませんでした: {viewer?.error ?? "不明なエラー"}</Line>
                )}
              </section>

              <ObsSettingsCard />

              <RecordSettingsCard />
            </div>
          </div>
        )}

        {tab === "adjust" && (
          <div className={columns}>
            <div className={column}>
              {/* オブジェクト */}
              <section className={card}>
                <h2 className={`${sectionTitle} flex items-center gap-1.5`}>
                  オブジェクトの数<Hint>OCR で読めなかったときや誤読したときに、手で直します</Hint>
                </h2>
                {/* ドラゴン: per side, as on the overlay. */}
                <div className="flex items-baseline justify-between">
                  <span className="font-medium">ドラゴン</span>
                  <Line className={`${muted} text-right`}>
                    {dragons?.soul_owner ? `ソウル: ${dragons.soul_owner === "blue" ? "BLUE SIDE" : "RED SIDE"}` : ""}
                  </Line>
                </div>
                <div className="mt-1 flex gap-2">
                  {(["blue", "red"] as const).map((side) => (
                    <DragonSide
                      key={side}
                      side={side}
                      takes={(dragons?.takes ?? []).filter((t) => t.side === side)}
                      soulTaken={!!dragons?.soul_owner}
                      riftElement={game?.next_drake.soul ?? null}
                      disabled={!game}
                      onAdd={(element) => call("add_dragon", { side, element })}
                      onUndo={() => call("undo_dragon", { side })}
                    />
                  ))}
                </div>
                <History
                  className="mt-1 mb-2"
                  items={(dragons?.takes ?? []).map((t) => ({ time: t.time, side: t.side, text: drakeName(t.element) }))}
                  teamLabel={(side) => (side === "blue" ? "Blue" : "Red")}
                />
                <div className="grid grid-cols-[6rem_auto_auto_auto_1fr] items-center gap-x-2 gap-y-1">
                  {/* バロン */}
                  <span className="font-medium mt-1">バロン</span>
                  {(["blue", "red"] as const).map((side) => (
                    <button
                      key={side}
                      onClick={() => call("add_baron", { side })}
                      disabled={!game}
                      className={`${sideButton[side]} w-28 truncate px-2 mt-1`}
                    >
                      {teamLabel(side)} +1
                    </button>
                  ))}
                  <button
                    onClick={() => call("undo_baron")}
                    disabled={barons?.source !== "manual" || !barons.takes.length}
                    className={`${grey} w-20 mt-1`}
                  >
                    取り消し
                  </button>
                  <span />
                  <span />
                  <History
                    className="col-span-4"
                    items={(barons?.takes ?? []).map((t) => ({ time: t.time, side: t.side }))}
                    teamLabel={teamLabel}
                  />

                  {/* グラブ */}
                  <span className="font-medium mt-1">グラブ</span>
                  {(["blue", "red"] as const).map((side) => (
                    <Stepper
                      key={side}
                      side={side}
                      label={teamLabel(side)}
                      value={grubs[side]}
                      disabled={!game}
                      canIncrease={grubs.blue + grubs.red < GRUBS_PER_GAME}
                      onChange={(count) => call("set_grubs", { side, count })}
                    />
                  ))}
                  <span className={`mt-1 text-xs ${muted}`}>
                    計 {grubs.blue + grubs.red} / {GRUBS_PER_GAME}
                  </span>
                  <span />
                </div>
              </section>
            </div>

            <div className={column}>
              {/* リザルト */}
              <section className={card}>
                <h2 className={`${sectionTitle} flex items-center gap-1.5`}>リザルト画面<Hint>試合が終わると、League クライアントの集計（勝敗・与ダメージなど）を読み込みます。観戦では集計が届かないことがあるので、そのときは勝利チームを選んでください。次の試合が始まるまで残ります</Hint></h2>
                {state?.result ? (
                  <>
                    <Line className={muted}>
                      {`${formatTime(state.result.game_time)} まで記録（${state.result.frames.length} 分ぶん）・`}
                      {state.result.eog ? <span className={GOOD}>試合終了の集計あり</span> : <span className={WARN}>試合終了の集計待ち</span>}
                    </Line>
                    <div className="mt-2 flex items-center gap-2">
                      <span className={`w-16 ${muted}`}>勝利</span>
                      {(
                        [
                          [null, autoWinnerLabel(state.result.eog?.winner ?? state.result.winner_nexus ?? null)],
                          ["blue", "Blue"],
                          ["red", "Red"],
                        ] as const
                      ).map(([side, label]) => (
                        <button
                          key={label}
                          onClick={() => call("set_result_winner", { winner: side })}
                          className={`${grey} px-3 ${state.result?.winner_manual === side ? "ring-2 ring-[#d9bd82]" : ""}`}
                        >
                          {label}
                        </button>
                      ))}
                    </div>
                  </>
                ) : (
                  <Line className={muted}>まだ試合を記録していません（データ取得が ON の間、試合中に記録します）</Line>
                )}
              </section>
            </div>
          </div>
        )}

        {tab === "logs" && (
          <div className={columns}>
            <div className={column}>
              {/* What the screen reading has picked up. */}
              <section className={card}>
                <h2 className={`${sectionTitle} flex items-center gap-1.5`}>読み取りの結果<Hint>誤読したときは「取り消し」か、「手動調整」タブのオブジェクトの数で直してください</Hint></h2>
                <div className="grid grid-cols-[7rem_1fr] items-center gap-x-3 gap-y-2">
                  <span className={muted}>スコアボード</span>
                  <Line className={scoreboardRows === null ? muted : scoreboardRows === 10 ? GOOD : WARN}>
                    {scoreboardRows === null ? "—" : `${scoreboardRows} / 10 人のゴールドを読み取り`}
                  </Line>

                  <span className={muted}>読んだ文字</span>
                  <Line title={ocr?.last_text ?? undefined}>
                    <code className={code}>{ocr?.last_text ?? "—"}</code>
                  </Line>

                  <span className={muted}>記録したもの</span>
                  <div className="flex items-center gap-2 min-w-0">
                    <Line className="flex-1 min-w-0">
                      {ocr?.last_announcement ? (
                        <>
                          <span className={sideText[ocr.last_announcement.side]}>{teamLabel(ocr.last_announcement.side)}</span>{" "}
                          {objectiveLabel(ocr.last_announcement.objective)}
                        </>
                      ) : (
                        "—"
                      )}
                    </Line>
                    <button onClick={() => call("undo_announcement")} disabled={!ocr?.last_announcement} className={`${grey} w-20`}>
                      取り消し
                    </button>
                  </div>
                </div>
              </section>

            {/* イベントログ */}
            <section className={card}>
              <h2 className={sectionTitle}>イベントログ</h2>
              <div className="h-[32rem] overflow-y-auto border border-[#2a2d36] rounded">
                <table className="w-full">
                  <thead className={`bg-[#23262e] ${muted} sticky top-0`}>
                    <tr>
                      <th className="px-3 py-1 text-left font-medium w-16">ID</th>
                      <th className="px-3 py-1 text-left font-medium">イベント</th>
                      <th className="px-3 py-1 text-left font-medium w-24">時間</th>
                    </tr>
                  </thead>
                  <tbody>
                    {game?.events.map((e, index) => (
                      <tr key={e.eventID} className={index % 2 === 0 ? "bg-[#1b1d23]" : "bg-[#17191e]"}>
                        <td className={`px-3 py-0.5 tabular-nums ${muted}`}>{e.eventID}</td>
                        <td className="px-3 py-0.5">{e.eventName}</td>
                        <td className="px-3 py-0.5 tabular-nums">{formatTime(e.eventTime)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {!game?.events.length && <p className={`px-3 py-2 ${faint}`}>まだイベントはありません</p>}
              </div>
            </section>
            </div>

            {/* アイコン一覧 */}
            <section className={card}>
              <h2 className={`${sectionTitle} flex items-center gap-1.5`}>
                アイコン一覧<Hint align="right">オーバーレイの背景色で、大きいサイズと実際のサイズを並べています</Hint>
              </h2>
              <div className="grid grid-cols-4 gap-2">
                {ICONS.map(({ label, icon }, i) => (
                  // The drakes start their own row.
                  <figure key={label} className={`m-0 flex flex-col items-center gap-1 ${i === FIRST_DRAKE ? "col-start-1" : ""}`}>
                    <div
                      className="w-full h-16 rounded border border-[#2a2d36] flex items-center justify-center gap-3"
                      style={{ backgroundColor: overlayBackground, color: ICON_GOLD }}
                    >
                      {icon("w-9 h-9")}
                      {icon("w-5 h-5")}
                    </div>
                    <figcaption className={`text-xs ${muted}`}>{label}</figcaption>
                  </figure>
                ))}
              </div>
            </section>
          </div>
        )}
      </div>
    </div>
  );
};

/** The dragons by element (as in mapTerrain), Elder last, with their names. */
const DRAKES = [
  ["Infernal", "インファーナル"],
  ["Ocean", "オーシャン"],
  ["Mountain", "マウンテン"],
  ["Cloud", "クラウド"],
  ["Hextech", "ヘクステック"],
  ["Chemtech", "ケミテック"],
  ["Elder", "エルダー"],
] as const;
const drakeName = (element: string | null) => DRAKES.find(([e]) => e === element)?.[1] ?? "属性不明";

/** Slots always drawn per side: four dragons give the soul. */
const DRAGON_SLOTS = 4;

/**
 * One side's dragons, laid out as on the overlay: the first next to the
 * middle, each new one further out (blue grows to the left, red to the
 * right). "削除" at the outer end takes back the newest, if the app recorded
 * it (one from the game's own events can't be). Below, a button per dragon
 * adds one of that kind at the outer end, now: the elements until a soul is
 * taken, then only Elder; "?" when the kind isn't known. The rift's element,
 * once known, is marked.
 */
const DragonSide: React.FC<{
  side: Side;
  takes: DragonTake[];
  soulTaken: boolean;
  riftElement: string | null;
  disabled: boolean;
  onAdd: (element: string | null) => void;
  onUndo: () => void;
}> = ({ side, takes, soulTaken, riftElement, disabled, onAdd, onUndo }) => {
  const newest = takes[takes.length - 1];
  const empty = Math.max(0, DRAGON_SLOTS - takes.length);
  // Blue reads from the middle (right) outwards: reversed rows.
  const row = side === "blue" ? "flex-row-reverse" : "";
  return (
    <div className="flex-1 min-w-0 rounded border border-[#2a2d36] bg-[#121318] px-3 py-2">
      <div className={`flex items-center ${side === "blue" ? "" : "flex-row-reverse"}`}>
        <span className={`text-xs font-semibold tracking-wide ${sideText[side]}`}>{side === "blue" ? "BLUE SIDE" : "RED SIDE"}</span>
      </div>
      <div className={`mt-1.5 h-9 flex items-center gap-1.5 overflow-x-auto ${row} ${side === "blue" ? "justify-start" : ""}`}>
        {takes.map((t, i) => (
          <span
            key={i}
            title={`${formatTime(t.time)} ${drakeName(t.element)}${t.own ? "" : "（ゲームのイベント）"}`}
            className="w-8 h-8 shrink-0 rounded-full flex items-center justify-center bg-[#1b1d23]"
            style={{ boxShadow: `inset 0 0 0 2px ${elementHex(t.element) ?? ICON_GOLD}` }}
          >
            <ElementIcon element={t.element} className="w-5 h-5" />
          </span>
        ))}
        {Array.from({ length: empty }, (_, i) => (
          <span key={`e${i}`} className="w-8 h-8 shrink-0 rounded-full bg-white/5" />
        ))}
        <button onClick={onUndo} disabled={disabled || !newest?.own} className={`${grey} w-14 shrink-0`} title="いちばん外側（最新）を消す">
          削除
        </button>
      </div>
      <div className={`mt-2 flex flex-wrap gap-1 ${row}`}>
        {DRAKES.map(([element, label]) => {
          const isElder = element === "Elder";
          const rift = !isElder && element === riftElement;
          return (
            <button
              key={element}
              onClick={() => onAdd(element)}
              disabled={disabled || isElder !== soulTaken}
              title={`${label}${rift ? "（このマップの属性）" : ""} を追加`}
              aria-label={`${label} を追加`}
              className={`${grey} w-8 px-0 flex items-center justify-center ${rift ? "ring-2 ring-[#d9bd82]" : ""}`}
            >
              <ElementIcon element={element} className="w-5 h-5" />
            </button>
          );
        })}
        <button
          onClick={() => onAdd(null)}
          disabled={disabled || soulTaken}
          title="属性不明 を追加"
          aria-label="属性不明 を追加"
          className={`${grey} w-8 px-0 text-[#d9bd82] font-bold`}
        >
          ?
        </button>
      </div>
    </div>
  );
};

// The overlay's gold (--arcane-gold in css/overlay.css), for the icons drawn in the text colour.
const ICON_GOLD = "#d9bd82";

/** Every icon in overlay/icons.tsx, for checking how they look: objectives and stats, then the drakes. */
const ICONS: { label: string; icon: (className: string) => React.ReactNode }[] = [
  { label: "タワー", icon: (c) => <TowerIcon className={c} /> },
  { label: "インヒビター", icon: (c) => <InhibitorIcon className={c} /> },
  { label: "ゴールド", icon: (c) => <GoldIcon className={c} /> },
  { label: "キル", icon: (c) => <KillsIcon className={c} /> },
  { label: "ヴォイドグラブ", icon: (c) => <GrubIcon className={c} /> },
  { label: "リフトヘラルド", icon: (c) => <HeraldIcon className={c} /> },
  { label: "バロン", icon: (c) => <BaronIcon className={c} /> },
  { label: "属性不明", icon: (c) => <ElementIcon className={c} /> },
  ...DRAKES.map(([element, label]) => ({ label, icon: (c: string) => <ElementIcon element={element} className={c} /> })),
];
const FIRST_DRAKE = ICONS.findIndex(({ label }) => label === "属性不明");

/** The takes so far on one fixed-height line, newest last; scrolls sideways when long. */
const History: React.FC<{
  items: { time: number; side: Side; text?: string }[];
  teamLabel: (side: Side) => string;
  className?: string;
}> = ({ items, teamLabel, className = "" }) => (
  <div className={`h-5 leading-5 overflow-x-auto overflow-y-hidden whitespace-nowrap text-xs ${muted} ${className}`}>
    {items.length === 0
      ? "—"
      : items.map((t, i) => (
          <span key={i} className="mr-3">
            <span className="tabular-nums">{formatTime(t.time)}</span> <span className={sideText[t.side]}>{teamLabel(t.side)}</span>
            {t.text && ` ${t.text}`}
          </span>
        ))}
  </div>
);

/** − n + for one team's count. */
const Stepper: React.FC<{
  side: Side;
  label: string;
  value: number;
  disabled: boolean;
  canIncrease: boolean;
  onChange: (value: number) => void;
}> = ({ side, label, value, disabled, canIncrease, onChange }) => (
  <div className="w-28 h-8 mt-1 flex items-center rounded border border-[#343845] bg-[#121318] overflow-hidden">
    <button
      onClick={() => onChange(value - 1)}
      disabled={disabled || value <= 0}
      className={`${grey} w-7 h-full px-0 rounded-none`}
      aria-label={`${label} を 1 減らす`}
    >
      −
    </button>
    <span className={`flex-1 min-w-0 text-center truncate ${sideText[side]}`} title={label}>
      <span className="tabular-nums font-semibold">{value}</span>
      <span className="ml-1 text-xs">{label}</span>
    </span>
    <button
      onClick={() => onChange(value + 1)}
      disabled={disabled || !canIncrease}
      className={`${grey} w-7 h-full px-0 rounded-none`}
      aria-label={`${label} を 1 増やす`}
    >
      +
    </button>
  </div>
);

export default GameStatus;
