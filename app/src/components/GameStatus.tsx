import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { getVersion } from "@tauri-apps/api/app";
import appIcon from "../../src-tauri/icons/icon.svg";
import type { ViewerInfo } from "../bindings/ViewerInfo";
import { useViewState } from "../hooks/useViewState";
import { formatTime } from "../lib/time";
import type { Objective } from "../bindings/Objective";
import { BaronIcon, ElementIcon, GoldIcon, GrubIcon, HeraldIcon, InhibitorIcon, KillsIcon, TowerIcon } from "./overlay/icons";

/*
 * Every control keeps its size whatever it shows (ON/OFF, "コピーしました",
 * a status message, an empty history), so nothing shifts when a button is
 * pressed or the state changes: buttons have fixed widths and one height,
 * and every status line is always there, with "—" when there is nothing.
 */

type Side = "blue" | "red";

const card = "bg-white shadow-sm rounded-lg px-4 py-3";
const sectionTitle = "text-xs font-semibold text-gray-500 uppercase tracking-wide mb-2";
const button =
  "h-8 shrink-0 px-2 rounded text-sm font-medium whitespace-nowrap transition-colors disabled:opacity-40 disabled:cursor-not-allowed";
const grey = `${button} bg-gray-200 text-gray-800 hover:bg-gray-300`;
const sideButton: Record<Side, string> = {
  blue: `${button} bg-blue-600 text-white hover:bg-blue-700`,
  red: `${button} bg-red-600 text-white hover:bg-red-700`,
};
const sideText: Record<Side, string> = { blue: "text-blue-600", red: "text-red-600" };

const OCR_STATE: Record<string, { label: string; className: string }> = {
  off: { label: "停止中", className: "text-gray-500" },
  running: { label: "読み取り中", className: "text-green-600" },
  "no-window": { label: "ゲームのウィンドウが見つかりません", className: "text-amber-600" },
  unsupported: { label: "この環境では使えません", className: "text-gray-500" },
  error: { label: "エラー", className: "text-red-600" },
};

const objectiveLabel = (objective: Objective) =>
  objective.kind === "Dragon"
    ? `${objective.element} ドラゴン`
    : { Voidgrubs: "ヴォイドグラブ", RiftHerald: "リフトヘラルド", Baron: "バロン", Elder: "エルダードラゴン" }[objective.kind];

// Same as DEFAULT_OVERLAY_BACKGROUND in src-tauri/src/state.rs (deep dark grey).
const DEFAULT_OVERLAY_BACKGROUND = "#1c1d22";
const GRUBS_PER_GAME = 3;

/** An on/off button whose two states have the same size. */
const Toggle: React.FC<{ on: boolean; onClick: () => void; labels?: [string, string]; className?: string }> = ({
  on,
  onClick,
  labels = ["ON", "OFF"],
  className = "w-20",
}) => (
  <button
    onClick={onClick}
    aria-pressed={on}
    className={`${button} ${className} ${on ? "bg-green-600 text-white hover:bg-green-700" : "bg-gray-200 text-gray-700 hover:bg-gray-300"}`}
  >
    {on ? labels[0] : labels[1]}
  </button>
);

/** One line of text that never wraps or changes the layout's height; the full text is in the tooltip. */
const Line: React.FC<{ children: React.ReactNode; title?: string; className?: string }> = ({ children, title, className = "" }) => (
  <span className={`block h-5 leading-5 truncate ${className}`} title={title}>
    {children}
  </span>
);

const GameStatus: React.FC = () => {
  const state = useViewState();
  const [viewer, setViewer] = useState<ViewerInfo>();
  const [blue, setBlue] = useState("");
  const [red, setRed] = useState("");
  const [copied, setCopied] = useState(false);
  const [version, setVersion] = useState<string>();

  useEffect(() => {
    invoke<ViewerInfo>("viewer_info").then(setViewer).catch(console.error);
    // The app's version (tauri.conf.json), so it always matches the build.
    getVersion().then(setVersion).catch(console.error);
  }, []);

  // Fill the inputs from the stored team names once the first state arrives.
  const teamsLoaded = state !== undefined;
  useEffect(() => {
    if (state) {
      setBlue(state.teams.blue);
      setRed(state.teams.red);
    }
  }, [teamsLoaded]);

  const tracking = state?.tracking ?? false;
  const game = state?.game;
  const teamLabel = (side: Side) => (side === "blue" ? state?.teams.blue : state?.teams.red) || (side === "blue" ? "Blue" : "Red");
  const call = (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args).catch(console.error);

  const overlayBackground = state?.overlay_background ?? DEFAULT_OVERLAY_BACKGROUND;
  const showPlayerStats = state?.show_player_stats ?? true;
  const dragons = game?.dragons;
  const barons = game?.barons;
  const grubs = { blue: game?.scoreboard.blue.grubs ?? 0, red: game?.scoreboard.red.grubs ?? 0 };
  const ocr = state?.ocr;
  const ocrState = OCR_STATE[ocr?.state ?? "off"] ?? { label: ocr?.state ?? "", className: "text-gray-600" };
  const scoreboardRows = ocr?.scoreboard_rows ?? null;
  const debugDir = ocr?.debug_dir ?? null;

  const connection = !tracking
    ? { text: "取得を停止しています", className: "text-gray-500" }
    : state?.connected
      ? { text: "ゲームに接続中", className: "text-green-600" }
      : { text: `ゲームに未接続: ${state?.last_error ?? "待機中"}`, className: "text-red-600" };

  const applyTeams = (e: React.FormEvent) => {
    e.preventDefault();
    call("set_teams", { teams: { blue, red } });
  };

  const copyUrl = async () => {
    if (!viewer?.url) return;
    await navigator.clipboard.writeText(viewer.url);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <div className="p-4 max-w-4xl mx-auto bg-gray-100 min-h-screen space-y-3 text-sm text-gray-900">
      <header className="flex items-center gap-2.5 px-1">
        <img src={appIcon} alt="" className="w-8 h-8" />
        <h1 className="text-base font-bold tracking-wide">LOL TOURNEY UI</h1>
        <span className="ml-auto text-xs text-gray-500 tabular-nums">{version ? `v${version}` : ""}</span>
      </header>
      {/* 取得と配信 */}
      <section className={card}>
        <h2 className={sectionTitle}>取得と配信</h2>
        <div className="grid grid-cols-[auto_1fr] items-center gap-x-3 gap-y-2">
          <Toggle on={tracking} onClick={() => call("set_tracking", { tracking: !tracking })} labels={["取得中", "停止中"]} className="w-24" />
          <Line className={connection.className} title={connection.text}>
            {connection.text}
          </Line>

          <span className="w-24 text-gray-500">Viewer URL</span>
          {viewer?.url ? (
            <div className="flex items-center gap-2 min-w-0">
              <code className="flex-1 min-w-0 h-8 leading-8 px-2 rounded bg-gray-100 truncate" title={viewer.url}>
                {viewer.url}
              </code>
              <button onClick={copyUrl} className={`${grey} w-32`}>
                {copied ? "コピーしました" : "コピー"}
              </button>
              <button onClick={() => openUrl(viewer.url!)} className={`${grey} w-32`}>
                ブラウザで開く
              </button>
            </div>
          ) : (
            <Line className="text-red-600">Viewer サーバーを起動できませんでした: {viewer?.error ?? "不明なエラー"}</Line>
          )}
        </div>
      </section>

      {/* オーバーレイ */}
      <section className={card}>
        <h2 className={sectionTitle}>オーバーレイ</h2>
        <div className="space-y-2">
          <form onSubmit={applyTeams} className="flex items-center gap-2">
            <span className="w-24 shrink-0 text-gray-500">チーム名</span>
            <label className="flex-1 flex items-center gap-1.5 min-w-0">
              <span className={`w-8 shrink-0 font-semibold ${sideText.blue}`}>Blue</span>
              <input value={blue} onChange={(e) => setBlue(e.target.value)} className="flex-1 min-w-0 h-8 border border-gray-300 rounded px-2" />
            </label>
            <label className="flex-1 flex items-center gap-1.5 min-w-0">
              <span className={`w-8 shrink-0 font-semibold ${sideText.red}`}>Red</span>
              <input value={red} onChange={(e) => setRed(e.target.value)} className="flex-1 min-w-0 h-8 border border-gray-300 rounded px-2" />
            </label>
            <button type="submit" className={`${grey} w-20`}>
              反映
            </button>
          </form>

          <div className="flex items-center gap-2">
            <span className="w-24 shrink-0 text-gray-500">スタッツ</span>
            <Toggle
              on={showPlayerStats}
              onClick={() => call("set_show_player_stats", { show: !showPlayerStats })}
              labels={["表示中", "非表示"]}
              className="w-20"
            />
            <span className="w-20 shrink-0 ml-6 text-gray-500">背景色</span>
            {/* A swatch of the current colour; the (invisible) native picker on top opens on click. */}
            <label className="relative block w-12 h-8 shrink-0 rounded border border-gray-300 cursor-pointer" style={{ backgroundColor: overlayBackground }}>
              <input
                type="color"
                value={overlayBackground}
                onChange={(e) => call("set_overlay_background", { colour: e.target.value })}
                className="absolute inset-0 w-full h-full opacity-0 cursor-pointer"
                aria-label="オーバーレイの背景色"
              />
            </label>
            <code className="w-16 shrink-0 text-gray-600">{overlayBackground}</code>
            <button
              onClick={() => call("set_overlay_background", { colour: DEFAULT_OVERLAY_BACKGROUND })}
              disabled={overlayBackground === DEFAULT_OVERLAY_BACKGROUND}
              className={`${grey} w-32`}
            >
              デフォルトに戻す
            </button>
          </div>
        </div>
      </section>

      {/* オブジェクト */}
      <section className={card}>
        <div className="flex items-baseline justify-between">
          <h2 className={sectionTitle}>オブジェクト</h2>
          <span className="text-xs text-gray-400">OCR で読めなかったときや誤読したときに、手で直します</span>
        </div>
        <div className="grid grid-cols-[6rem_auto_auto_auto_1fr] items-center gap-x-2 gap-y-1">
          {/* ドラゴン */}
          <span className="font-medium">ドラゴン</span>
          {(["blue", "red"] as const).map((side) => (
            <button key={side} onClick={() => call("add_dragon", { side })} disabled={!game} className={`${sideButton[side]} w-28 truncate px-2`}>
              {teamLabel(side)} +1
            </button>
          ))}
          <button
            onClick={() => call("undo_dragon")}
            disabled={dragons?.source !== "manual" || !dragons.takes.length}
            className={`${grey} w-20`}
          >
            取り消し
          </button>
          <Line className="text-gray-600">{dragons?.soul_owner ? `ソウル: ${teamLabel(dragons.soul_owner)}` : ""}</Line>
          <span />
          <History
            className="col-span-4"
            items={(dragons?.takes ?? []).map((t) => ({ time: t.time, side: t.side, text: t.element ?? "属性不明" }))}
            teamLabel={teamLabel}
          />

          {/* バロン */}
          <span className="font-medium mt-1">バロン</span>
          {(["blue", "red"] as const).map((side) => (
            <button key={side} onClick={() => call("add_baron", { side })} disabled={!game} className={`${sideButton[side]} w-28 truncate px-2 mt-1`}>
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
          <History className="col-span-4" items={(barons?.takes ?? []).map((t) => ({ time: t.time, side: t.side }))} teamLabel={teamLabel} />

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
          <span className="mt-1 text-gray-500 text-xs">
            計 {grubs.blue + grubs.red} / {GRUBS_PER_GAME}
          </span>
          <span />
        </div>
      </section>

      {/* アナウンスの読み取り(OCR) */}
      <section className={card}>
        <h2 className={sectionTitle}>画面の読み取り(OCR)</h2>
        <div className="grid grid-cols-[6rem_1fr] items-center gap-x-2 gap-y-1.5">
          <Toggle on={ocr?.enabled ?? false} onClick={() => call("set_ocr_enabled", { enabled: !ocr?.enabled })} className="w-24" />
          <div className="flex items-center gap-3 min-w-0">
            <label className="flex items-center gap-2 shrink-0">
              <span className="text-gray-500">ゲームの言語</span>
              <select
                value={ocr?.language ?? "japanese"}
                onChange={(e) => call("set_ocr_language", { language: e.target.value })}
                className="h-8 border border-gray-300 rounded px-2 bg-white"
              >
                <option value="japanese">日本語</option>
                <option value="english">English</option>
              </select>
            </label>
            <Line className={`flex-1 min-w-0 text-right ${ocrState.className}`} title={ocr?.error ?? undefined}>
              {ocrState.label}
              {ocr?.error && `: ${ocr.error}`}
            </Line>
          </div>

          <span className="text-gray-500">読んだ文字</span>
          <Line title={ocr?.last_text ?? undefined}>
            <code className="bg-gray-100 rounded px-1">{ocr?.last_text ?? "—"}</code>
          </Line>

          <span className="text-gray-500">記録したもの</span>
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

          <span className="text-gray-500">スコアボード</span>
          <Line className={scoreboardRows === null ? "text-gray-500" : scoreboardRows === 10 ? "text-green-600" : "text-amber-600"}>
            {scoreboardRows === null ? "—" : `${scoreboardRows} / 10 人のゴールドを読み取り`}
          </Line>

          <span className="text-gray-500">デバッグ保存</span>
          <div className="flex items-center gap-2 min-w-0">
            <Toggle on={debugDir !== null} onClick={() => call("set_ocr_debug", { enabled: debugDir === null })} labels={["保存中", "OFF"]} />
            <Line className="flex-1 min-w-0 text-gray-600" title={debugDir ?? undefined}>
              {debugDir ? <code className="bg-gray-100 rounded px-1">{debugDir}</code> : "スコアボードの読み取り画像と結果をフォルダーに保存します"}
            </Line>
          </div>
        </div>
        <p className="mt-2 text-xs text-gray-400">
          ゲーム画面中央のアナウンスを読み、ドラゴン・バロン・ヘラルド・グラブを記録します。下部のスコアボードからは、各選手の累計ゴールドとシャットダウンゴールドを読みます（1920×1080
          のみ）。Windows 専用。ゲームはボーダーレスかウィンドウモードで表示してください
        </p>
      </section>

      {/* イベントログ */}
      <section className={card}>
        <h2 className={sectionTitle}>イベントログ</h2>
        <div className="h-40 overflow-y-auto border border-gray-200 rounded">
          <table className="w-full">
            <thead className="bg-gray-100 text-gray-600 sticky top-0">
              <tr>
                <th className="px-3 py-1 text-left font-medium w-16">ID</th>
                <th className="px-3 py-1 text-left font-medium">イベント</th>
                <th className="px-3 py-1 text-left font-medium w-24">時間</th>
              </tr>
            </thead>
            <tbody>
              {game?.events.map((e, index) => (
                <tr key={e.eventID} className={index % 2 === 0 ? "bg-white" : "bg-gray-50"}>
                  <td className="px-3 py-0.5 tabular-nums">{e.eventID}</td>
                  <td className="px-3 py-0.5">{e.eventName}</td>
                  <td className="px-3 py-0.5 tabular-nums">{formatTime(e.eventTime)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      {/* アイコン一覧 */}
      <section className={card}>
        <div className="flex items-baseline justify-between">
          <h2 className={sectionTitle}>アイコン一覧</h2>
          <span className="text-xs text-gray-400">オーバーレイの背景色で、大きいサイズと実際のサイズを並べています</span>
        </div>
        <div className="grid grid-cols-8 gap-2">
          {ICONS.map(({ label, icon }, i) => (
            // The drakes start their own row.
            <figure key={label} className={`m-0 flex flex-col items-center gap-1 ${i === FIRST_DRAKE ? "col-start-1" : ""}`}>
              <div
                className="w-full h-16 rounded flex items-center justify-center gap-3"
                style={{ backgroundColor: overlayBackground, color: ICON_GOLD }}
              >
                {icon("w-9 h-9")}
                {icon("w-5 h-5")}
              </div>
              <figcaption className="text-xs text-gray-600">{label}</figcaption>
            </figure>
          ))}
        </div>
      </section>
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
  ...(
    [
      ["Infernal", "インファーナル"],
      ["Ocean", "オーシャン"],
      ["Mountain", "マウンテン"],
      ["Cloud", "クラウド"],
      ["Hextech", "ヘクステック"],
      ["Chemtech", "ケミテック"],
      ["Elder", "エルダー"],
    ] as const
  ).map(([element, label]) => ({ label, icon: (c: string) => <ElementIcon element={element} className={c} /> })),
];
const FIRST_DRAKE = ICONS.findIndex(({ label }) => label === "属性不明");

/** The takes so far on one fixed-height line, newest last; scrolls sideways when long. */
const History: React.FC<{
  items: { time: number; side: Side; text?: string }[];
  teamLabel: (side: Side) => string;
  className?: string;
}> = ({ items, teamLabel, className = "" }) => (
  <div className={`h-5 leading-5 overflow-x-auto overflow-y-hidden whitespace-nowrap text-xs text-gray-600 ${className}`}>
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
  <div className="w-28 h-8 mt-1 flex items-center rounded border border-gray-300 bg-white overflow-hidden">
    <button onClick={() => onChange(value - 1)} disabled={disabled || value <= 0} className={`${grey} w-7 h-full px-0 rounded-none`} aria-label={`${label} を 1 減らす`}>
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
