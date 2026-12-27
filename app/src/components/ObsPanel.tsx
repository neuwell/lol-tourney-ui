import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ObsRole } from "../bindings/ObsRole";
import type { ObsState } from "../bindings/ObsState";
import ObsSetup from "./ObsSetup";
import { useObsState } from "../hooks/useObsState";
import { useReplayState } from "../hooks/useReplayState";
import { BAD, card, faint, field, GOOD, grey, Hint, HoldButton, Line, muted, sectionTitle, Toggle, WARN } from "./panel";

/*
 * OBS from the Control Panel (obs-websocket, src-tauri/src/obs.rs):
 * - ObsSceneCard (操作): a button per screen, red for the one on air; held
 *   down for a moment to switch, so a stray click can't.
 * - ObsSettingsCard (設定): the connection (turned on above the tabs), which OBS scene is which screen,
 *   and the automatic switches.
 */

export const ROLES: { role: ObsRole; label: string }[] = [
  { role: "draft", label: "バンピック" },
  { role: "game", label: "インゲーム" },
  { role: "replay", label: "リプレイ" },
  { role: "result", label: "リザルト" },
];

/** The replay page starts well within this once its scene is on. */
const REPLAY_START_MS = 5000;

/** One line on the connection, for the switch above the tabs and the cards here. */
export const obsConnection = (obs: ObsState | undefined) =>
  !obs?.enabled
    ? { text: "OBS とつないでいません", className: muted }
    : obs.connected
      ? { text: `放送中: ${obs.current ?? "—"}`, className: GOOD }
      : { text: obs.error ?? "接続しています…", className: obs.error ? BAD : WARN };

/** Whether the replay scene came on but nothing has played: the browser source isn't set to reload. */
const useReplayMissing = (obs: ObsState | undefined, playing: boolean) => {
  const onReplay = !!obs?.connected && obs.current === obs.roles.replay;
  const [missing, setMissing] = useState(false);
  // Only when seen coming on: before that, it may have played already.
  const [cameOn, setCameOn] = useState(false);
  const [before, setBefore] = useState<boolean>();
  if (obs && before !== onReplay) {
    setBefore(onReplay);
    setCameOn(before === false && onReplay);
    setMissing(false);
  }
  useEffect(() => {
    if (!cameOn) return;
    if (playing) {
      setCameOn(false);
      setMissing(false);
      return;
    }
    const timer = setTimeout(() => setMissing(true), REPLAY_START_MS);
    return () => clearTimeout(timer);
  }, [cameOn, playing]);
  return missing;
};

export const ObsSceneCard: React.FC = () => {
  const obs = useObsState();
  const replay = useReplayState();
  const [error, setError] = useState<string>();
  const missing = useReplayMissing(obs, !!replay?.playing);
  const show = (role: ObsRole) =>
    invoke("show_obs_scene", { role })
      .then(() => setError(undefined))
      .catch((e) => setError(String(e)));

  // Only what went wrong: the connection and the scene on air show on the switch above the tabs.
  const problem = error
    ? { text: error, className: BAD }
    : missing
      ? {
          text: replay?.clips.length
            ? "リプレイが始まりません。OBS のリプレイのブラウザソースの設定を確認してください"
            : "保存した動画がないので、リプレイは流れません",
          className: WARN,
        }
      : null;
  return (
    <section className={card}>
      <div className="flex items-baseline justify-between gap-2">
        <h2 className={`${sectionTitle} flex items-center gap-1.5 shrink-0`}>
          OBS のシーン<span className={`${WARN} font-normal`}>（長押しで切り替え）</span><Hint>ボタンを 0.5 秒長押しすると OBS のシーンを切り替えます。赤が放送中のシーンです（OBS で切り替えても変わります）。リプレイが始まらないときは、ブラウザソースの「シーンがアクティブになったときにブラウザを更新」を ON にしてください</Hint>
        </h2>
        {problem && (
          <Line className={`min-w-0 text-xs ${problem.className}`} title={problem.text}>
            {problem.text}
          </Line>
        )}
      </div>
      <div className="grid grid-cols-4 gap-2">
        {ROLES.map(({ role, label }) => {
          const name = obs?.roles[role];
          const onAir = !!obs?.connected && obs.current === name;
          return (
            <HoldButton
              key={role}
              onHold={() => show(role)}
              disabled={!obs?.connected || !name || !obs.scenes.includes(name)}
              pressed={onAir}
              title={name}
              className={`!h-12 !font-bold ${
                onAir ? "bg-[#c23a52] text-white" : "bg-[#2a2d36] text-[#d6d9e2] hover:bg-[#343845] disabled:hover:bg-[#2a2d36]"
              }`}
            >
              {label}
            </HoldButton>
          );
        })}
      </div>
    </section>
  );
};

export const ObsSettingsCard: React.FC = () => {
  const obs = useObsState();
  const [port, setPort] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string>();
  const [setup, setSetup] = useState(false);
  const savedPort = obs?.port;
  useEffect(() => {
    if (savedPort !== undefined) setPort(String(savedPort));
  }, [savedPort]);

  const call = (cmd: string, args: Record<string, unknown>) =>
    invoke(cmd, args)
      .then(() => setError(undefined))
      .catch((e) => setError(String(e)));
  const portNumber = Number(port);
  const portValid = Number.isInteger(portNumber) && portNumber >= 1 && portNumber <= 65535;
  const apply = (e: React.FormEvent) => {
    e.preventDefault();
    if (!portValid) return;
    // An empty field keeps the saved password.
    call("set_obs_connection", { port: portNumber, password: password || null });
    setPassword("");
  };
  const line = error ? { text: error, className: BAD } : obsConnection(obs);

  return (
    <section className={card}>
      <h2 className={`${sectionTitle} flex items-center gap-1.5`}>
        OBS 連携
        <Hint>
          OBS（28 以降）の「ツール」→「WebSocket サーバー設定」で「WebSocket サーバーを有効にする」を ON にし、「接続情報を表示」のパスワードをここに入れてから、上の「OBS 連携」を ON にしてください。パスワードはこの PC のアプリのデータフォルダに保存します
        </Hint>
      </h2>
      <div className="mb-3 flex items-center gap-3">
        <button onClick={() => setSetup(true)} className={`${grey} w-36 font-bold`}>
          OBS を設定する
        </button>
        <span className={`min-w-0 text-xs ${muted}`}>シーン・リプレイの背景・スティンガーを、OBS で読み込めるファイルにします</span>
      </div>
      {setup && <ObsSetup onClose={() => setSetup(false)} />}
      <div className="grid grid-cols-[6rem_1fr] items-center gap-x-2 gap-y-2">
        <span className={muted}>接続</span>
        <Line className={`min-w-0 ${line.className}`} title={line.text}>
          {line.text}
        </Line>

        <span className={muted}>ポート</span>
        <form onSubmit={apply} className="flex items-center gap-2 min-w-0">
          <input
            value={port}
            onChange={(e) => setPort(e.target.value)}
            inputMode="numeric"
            aria-label="ポート"
            className={`w-20 shrink-0 ${field} ${portValid ? "" : "border-rose-400"}`}
          />
          <span className={`shrink-0 ml-2 ${muted}`}>パスワード</span>
          <input
            type="password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            placeholder={obs?.has_password ? "保存済み（変えるときだけ入力）" : "未設定"}
            aria-label="パスワード"
            autoComplete="off"
            className={`flex-1 min-w-0 ${field}`}
          />
          <button type="submit" disabled={!portValid} className={`${grey} w-20`}>
            反映
          </button>
        </form>

        {ROLES.map(({ role, label }) => {
          const name = obs?.roles[role] ?? "";
          const known = obs?.scenes.includes(name) ?? false;
          return (
            <React.Fragment key={role}>
              <span className={muted}>{label}</span>
              <div className="flex items-center gap-2 min-w-0">
                <select
                  value={name}
                  onChange={(e) => call("set_obs_role", { role, scene: e.target.value })}
                  disabled={!obs?.connected}
                  aria-label={`${label}のシーン`}
                  className={`w-56 disabled:opacity-50 ${field}`}
                >
                  {!known && <option value={name}>{name}</option>}
                  {obs?.scenes.map((s) => (
                    <option key={s} value={s}>
                      {s}
                    </option>
                  ))}
                </select>
                <Line className={`flex-1 min-w-0 text-xs ${obs?.connected && !known ? WARN : faint}`}>
                  {obs?.connected && !known ? "OBS にないシーンです。選び直してください" : ""}
                </Line>
              </div>
            </React.Fragment>
          );
        })}
      </div>
      <div className="mt-3 space-y-2">
        <div className="flex items-center gap-2">
          <Toggle on={obs?.auto_return ?? true} onClick={() => call("set_obs_auto_return", { on: !(obs?.auto_return ?? true) })} className="w-20 shrink-0" />
          <span>リプレイが終わったら戻る</span>
          <Hint>全部再生し終わったら、リプレイの前に映していたシーンに戻ります。途中で手動で切り替えたときは何もしません</Hint>
        </div>
        <div className="flex items-center gap-2">
          <Toggle on={obs?.auto_scenes ?? false} onClick={() => call("set_obs_auto_scenes", { on: !(obs?.auto_scenes ?? false) })} className="w-20 shrink-0" />
          <span>バンピックと試合の開始で切り替える</span>
          <Hint>
            チャンピオンセレクトが始まるとバンピックへ、試合が始まるとインゲームへ切り替えます（インゲームへは、バンピックを映しているときだけ）。「データ取得」が ON のときだけ働きます。リザルトへは手動で切り替えてください
          </Hint>
        </div>
      </div>
    </section>
  );
};
