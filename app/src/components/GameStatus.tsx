import React, { useEffect, useState } from 'react'
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { ViewerInfo } from "../bindings/ViewerInfo";
import { useViewState } from "../hooks/useViewState";
import { formatTime } from "../lib/time";
import type { Objective } from "../bindings/Objective";

const card = "bg-white shadow-md rounded-lg p-4";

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

const GameStatus: React.FC = () => {
  const state = useViewState();
  const [viewer, setViewer] = useState<ViewerInfo>();
  const [blue, setBlue] = useState("");
  const [red, setRed] = useState("");
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    invoke<ViewerInfo>("viewer_info").then(setViewer).catch(console.error);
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
  const gameTime = game?.game_time ?? 0;

  const toggleTracking = () =>
    invoke("set_tracking", { tracking: !tracking }).catch(console.error);

  const overlayBackground = state?.overlay_background ?? DEFAULT_OVERLAY_BACKGROUND;
  const setOverlayBackground = (colour: string) =>
    invoke("set_overlay_background", { colour }).catch(console.error);

  const dragons = game?.dragons;
  const barons = game?.barons;
  const addBaron = (side: "blue" | "red") => invoke("add_baron", { side }).catch(console.error);
  const undoBaron = () => invoke("undo_baron").catch(console.error);
  const addDragon = (side: "blue" | "red") => invoke("add_dragon", { side }).catch(console.error);
  const undoDragon = () => invoke("undo_dragon").catch(console.error);
  const teamLabel = (side: "blue" | "red") => (side === "blue" ? state?.teams.blue : state?.teams.red) ?? side;

  const ocr = state?.ocr;
  const setOcrEnabled = (enabled: boolean) => invoke("set_ocr_enabled", { enabled }).catch(console.error);
  const setOcrLanguage = (language: string) => invoke("set_ocr_language", { language }).catch(console.error);
  const undoAnnouncement = () => invoke("undo_announcement").catch(console.error);

  const showPlayerStats = state?.show_player_stats ?? true;
  const togglePlayerStats = () =>
    invoke("set_show_player_stats", { show: !showPlayerStats }).catch(console.error);

  const applyTeams = (e: React.FormEvent) => {
    e.preventDefault();
    invoke("set_teams", { teams: { blue, red } }).catch(console.error);
  };

  const copyUrl = async () => {
    if (!viewer?.url) return;
    await navigator.clipboard.writeText(viewer.url);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <div className="p-6 max-w-4xl mx-auto bg-gray-100 min-h-screen space-y-4">
      {/* 取得の開始・停止と接続状態 */}
      <div className={`${card} flex justify-between items-center`}>
        <button
          onClick={toggleTracking}
          className={`px-4 py-2 font-semibold rounded transition ${
            tracking ? "bg-green-500 text-white hover:bg-green-600" : "bg-gray-300 text-gray-700 hover:bg-gray-400"
          }`}
        >
          Auto Switch
        </button>
        <div className="text-right">
          <span className="text-lg font-semibold">{tracking ? "ON" : "OFF"}</span>
          {tracking && (
            <p className={`text-sm ${state?.connected ? "text-green-600" : "text-red-600"}`}>
              {state?.connected ? "ゲームに接続中" : `ゲームに未接続: ${state?.last_error ?? "待機中"}`}
            </p>
          )}
        </div>
      </div>

      {/* OBS 用 Viewer の URL */}
      <div className={card}>
        <p className="text-gray-500 text-sm mb-1">Viewer URL（OBS のブラウザソースに設定）</p>
        {viewer?.url ? (
          <div className="flex items-center gap-2">
            <code className="flex-1 bg-gray-100 rounded px-2 py-1 text-sm">{viewer.url}</code>
            <button onClick={copyUrl} className="px-3 py-1 text-sm rounded bg-gray-200 hover:bg-gray-300">
              {copied ? "コピーしました" : "コピー"}
            </button>
            <button onClick={() => openUrl(viewer.url!)} className="px-3 py-1 text-sm rounded bg-gray-200 hover:bg-gray-300">
              ブラウザで開く
            </button>
          </div>
        ) : (
          <p className="text-red-600 text-sm">Viewer サーバーを起動できませんでした: {viewer?.error ?? "不明なエラー"}</p>
        )}
      </div>

      {/* オーバーレイの表示切り替え */}
      <div className={`${card} flex justify-between items-center`}>
        <div>
          <p className="font-semibold">プレイヤースタッツ</p>
          <p className="text-gray-500 text-sm">オーバーレイの中央下に、両チームの K/D/A・CS・アイテムを表示します</p>
        </div>
        <button
          onClick={togglePlayerStats}
          className={`px-4 py-2 font-semibold rounded transition ${
            showPlayerStats ? "bg-green-500 text-white hover:bg-green-600" : "bg-gray-300 text-gray-700 hover:bg-gray-400"
          }`}
        >
          {showPlayerStats ? "表示中" : "非表示"}
        </button>
      </div>

      {/* ドラゴンの獲得 */}
      <div className={card}>
        <div className="flex justify-between items-start gap-4">
          <div>
            <p className="font-semibold">ドラゴンの獲得</p>
            <p className="text-gray-500 text-sm">
              ゲームから DragonKill が届けば自動で反映します。届かないときは、獲得した瞬間にボタンを押してください
            </p>
          </div>
          <span
            className={`shrink-0 text-xs px-2 py-0.5 rounded ${
              dragons?.source === "manual" ? "bg-amber-100 text-amber-800" : "bg-green-100 text-green-800"
            }`}
          >
            {dragons?.source === "manual" ? "手動入力" : "自動"}
          </span>
        </div>
        <div className="flex items-center gap-2 mt-3">
          <button
            onClick={() => addDragon("blue")}
            disabled={!game}
            className="px-4 py-1.5 rounded bg-blue-500 text-white hover:bg-blue-600 disabled:opacity-50"
          >
            {teamLabel("blue")} が獲得
          </button>
          <button
            onClick={() => addDragon("red")}
            disabled={!game}
            className="px-4 py-1.5 rounded bg-red-500 text-white hover:bg-red-600 disabled:opacity-50"
          >
            {teamLabel("red")} が獲得
          </button>
          <button onClick={undoDragon} className="px-3 py-1.5 text-sm rounded bg-gray-200 hover:bg-gray-300">
            取り消し
          </button>
          <span className="ml-auto text-sm text-gray-600">
            {dragons?.soul_owner && `ソウル: ${teamLabel(dragons.soul_owner)}`}
          </span>
        </div>
        {dragons && dragons.takes.length > 0 && (
          <ol className="mt-2 flex flex-wrap gap-x-3 gap-y-1 text-sm text-gray-700">
            {dragons.takes.map((t, i) => (
              <li key={i}>
                {formatTime(t.time)} <span className={t.side === "blue" ? "text-blue-600" : "text-red-600"}>{teamLabel(t.side)}</span>{" "}
                {t.element ?? "(属性不明)"}
              </li>
            ))}
          </ol>
        )}
      </div>

      {/* バロンの獲得 */}
      <div className={card}>
        <div className="flex justify-between items-start gap-4">
          <div>
            <p className="font-semibold">バロンの獲得</p>
            <p className="text-gray-500 text-sm">
              ゲームから BaronKill が届けば自動で反映します。届かないときは、獲得した瞬間にボタンを押してください(バロンバフの残り時間とバロンのタイマーに使います)
            </p>
          </div>
          <span
            className={`shrink-0 text-xs px-2 py-0.5 rounded ${
              barons?.source === "manual" ? "bg-amber-100 text-amber-800" : "bg-green-100 text-green-800"
            }`}
          >
            {barons?.source === "manual" ? "手動入力" : "自動"}
          </span>
        </div>
        <div className="flex items-center gap-2 mt-3">
          <button
            onClick={() => addBaron("blue")}
            disabled={!game}
            className="px-4 py-1.5 rounded bg-blue-500 text-white hover:bg-blue-600 disabled:opacity-50"
          >
            {teamLabel("blue")} が獲得
          </button>
          <button
            onClick={() => addBaron("red")}
            disabled={!game}
            className="px-4 py-1.5 rounded bg-red-500 text-white hover:bg-red-600 disabled:opacity-50"
          >
            {teamLabel("red")} が獲得
          </button>
          <button onClick={undoBaron} className="px-3 py-1.5 text-sm rounded bg-gray-200 hover:bg-gray-300">
            取り消し
          </button>
        </div>
        {barons && barons.takes.length > 0 && (
          <ol className="mt-2 flex flex-wrap gap-x-3 gap-y-1 text-sm text-gray-700">
            {barons.takes.map((t, i) => (
              <li key={i}>
                {formatTime(t.time)} <span className={t.side === "blue" ? "text-blue-600" : "text-red-600"}>{teamLabel(t.side)}</span>
              </li>
            ))}
          </ol>
        )}
      </div>

      {/* アナウンスの読み取り(OCR) */}
      <div className={card}>
        <div className="flex justify-between items-start gap-4">
          <div>
            <p className="font-semibold">アナウンスの読み取り(OCR)</p>
            <p className="text-gray-500 text-sm">
              ゲーム画面中央のアナウンス(「Red team has slain the Hextech Drake!」など)を読み取り、ドラゴン・バロン・ヘラルド・グラブの獲得を記録します。Windows 専用。ゲームはボーダーレスかウィンドウモードで表示してください
            </p>
          </div>
          <button
            onClick={() => setOcrEnabled(!ocr?.enabled)}
            className={`shrink-0 px-4 py-2 font-semibold rounded transition ${
              ocr?.enabled ? "bg-green-500 text-white hover:bg-green-600" : "bg-gray-300 text-gray-700 hover:bg-gray-400"
            }`}
          >
            {ocr?.enabled ? "ON" : "OFF"}
          </button>
        </div>
        <div className="flex items-center gap-3 mt-3 text-sm">
          <label className="flex items-center gap-2">
            ゲームの言語
            <select
              value={ocr?.language ?? "english"}
              onChange={(e) => setOcrLanguage(e.target.value)}
              className="border rounded px-2 py-1 bg-white"
            >
              <option value="english">English</option>
              <option value="japanese" disabled>
                日本語(準備中)
              </option>
            </select>
          </label>
          <span className={`ml-auto ${OCR_STATE[ocr?.state ?? "off"]?.className ?? "text-gray-600"}`}>
            {OCR_STATE[ocr?.state ?? "off"]?.label ?? ocr?.state}
            {ocr?.error && `: ${ocr.error}`}
          </span>
        </div>
        {ocr?.enabled && (
          <div className="mt-2 text-sm text-gray-700 space-y-1">
            <p>
              最後に読んだ文字: <code className="bg-gray-100 rounded px-1">{ocr.last_text ?? "—"}</code>
            </p>
            <div className="flex items-center gap-2">
              <span>
                最後に記録したもの:{" "}
                {ocr.last_announcement ? (
                  <>
                    <span className={ocr.last_announcement.side === "blue" ? "text-blue-600" : "text-red-600"}>
                      {teamLabel(ocr.last_announcement.side)}
                    </span>{" "}
                    {objectiveLabel(ocr.last_announcement.objective)}
                  </>
                ) : (
                  "—"
                )}
              </span>
              {ocr.last_announcement && (
                <button onClick={undoAnnouncement} className="px-2 py-0.5 text-xs rounded bg-gray-200 hover:bg-gray-300">
                  取り消し
                </button>
              )}
            </div>
          </div>
        )}
      </div>

      {/* オーバーレイの背景色 */}
      <div className={`${card} flex justify-between items-center gap-4`}>
        <div>
          <p className="font-semibold">オーバーレイの背景色</p>
          <p className="text-gray-500 text-sm">パネルの基準の色です。半透明で重ねるので、実際は少し薄く見えます</p>
        </div>
        <div className="flex items-center gap-2 shrink-0">
          {/* A swatch of the current colour; the (invisible) native picker on top opens on click. */}
          <label
            className="relative block w-12 h-9 rounded border border-gray-300 cursor-pointer"
            style={{ backgroundColor: overlayBackground }}
          >
            <input
              type="color"
              value={overlayBackground}
              onChange={(e) => setOverlayBackground(e.target.value)}
              className="absolute inset-0 w-full h-full opacity-0 cursor-pointer"
              aria-label="オーバーレイの背景色"
            />
          </label>
          <code className="text-sm text-gray-600 w-16">{overlayBackground}</code>
          <button
            onClick={() => setOverlayBackground(DEFAULT_OVERLAY_BACKGROUND)}
            disabled={overlayBackground === DEFAULT_OVERLAY_BACKGROUND}
            className="px-3 py-1 text-sm rounded bg-gray-200 hover:bg-gray-300 disabled:opacity-50"
          >
            デフォルトに戻す
          </button>
        </div>
      </div>

      {/* チーム名 */}
      <form onSubmit={applyTeams} className={`${card} flex items-end gap-2`}>
        <label className="flex-1 text-sm text-gray-500">
          Blue
          <input value={blue} onChange={(e) => setBlue(e.target.value)} className="block w-full border rounded px-2 py-1 text-gray-900" />
        </label>
        <label className="flex-1 text-sm text-gray-500">
          Red
          <input value={red} onChange={(e) => setRed(e.target.value)} className="block w-full border rounded px-2 py-1 text-gray-900" />
        </label>
        <button type="submit" className="px-4 py-1 rounded bg-blue-500 text-white hover:bg-blue-600">反映</button>
      </form>

      {/* ゲームタイマー */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <div className={`${card} text-center`}>
          <p className="text-gray-500 text-sm">Game Time</p>
          <p className="text-xl font-bold">{formatTime(gameTime)}</p>
        </div>

        <div className={`${card} text-center`}>
          <p className="text-gray-500 text-sm">Next Drake Status{game?.next_drake.soul ? ` (${game.next_drake.soul} Soul)` : ""}</p>
          <p className="text-xl font-bold">{formatTime((game?.next_drake.respawn_time ?? 300) - gameTime)}</p>
        </div>

        <div className={`${card} text-center`}>
          <p className="text-gray-500 text-sm">Next Baron Status</p>
          <p className="text-xl font-bold">
            {game?.next_baron.name ?? "Grub"} / {formatTime((game?.next_baron.respawn_time ?? 330) - gameTime)}
          </p>
        </div>
      </div>

      {/* イベントログテーブル */}
      <div className={card}>
        <h2 className="text-lg font-bold mb-2">Event Log</h2>
        <div className="max-h-64 overflow-y-auto">
          <table className="w-full border-collapse border border-gray-300">
            <thead className="bg-gray-200 text-gray-600 sticky top-0 z-10">
              <tr>
                <th className="border border-gray-300 px-4 py-2 text-left">ID</th>
                <th className="border border-gray-300 px-4 py-2 text-left">イベント名</th>
                <th className="border border-gray-300 px-4 py-2 text-left">発生時間</th>
              </tr>
            </thead>
            <tbody>
              {game?.events.map((e, index) => (
                <tr key={e.eventID} className={index % 2 === 0 ? "bg-gray-50" : "bg-white"}>
                  <td className="border border-gray-300 px-4 py-2">{e.eventID}</td>
                  <td className="border border-gray-300 px-4 py-2">{e.eventName}</td>
                  <td className="border border-gray-300 px-4 py-2">{formatTime(e.eventTime)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};

export default GameStatus;
