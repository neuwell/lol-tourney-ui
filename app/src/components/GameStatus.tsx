import React, { useEffect, useState } from 'react'
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { ViewerInfo } from "../bindings/ViewerInfo";
import { useViewState } from "../hooks/useViewState";
import { formatTime } from "../lib/time";

const card = "bg-white shadow-md rounded-lg p-4";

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
