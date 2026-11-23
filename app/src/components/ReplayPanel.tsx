import React, { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Clip } from "../bindings/Clip";
import type { RecordSettings } from "../bindings/RecordSettings";
import { useReplayState } from "../hooks/useReplayState";
import { BAD, button, card, code, faint, GOOD, grey, Line, muted, sectionTitle, WARN } from "./panel";

/*
 * The Control Panel's リプレイ tab, in two columns:
 * - left: the recorder (what it is doing; turned on above the tabs), the buttons that save the
 *   last 15/20/30 seconds, what the replay scene is playing with the seconds
 *   left, the recording's quality settings, and the scene's URL for OBS.
 * - right: the queue (played in order the next time the replay scene loads,
 *   instead of the newest clip) and the saved clips, newest first (each can
 *   be deleted, with a second click to confirm).
 */

const LENGTHS = [15, 20, 30] as const;

export const RECORDER_STATE: Record<string, { label: string; className: string }> = {
  off: { label: "停止中", className: muted },
  starting: { label: "起動中", className: WARN },
  recording: { label: "録画中", className: GOOD },
  "no-window": { label: "ゲームのウィンドウが見つかりません", className: WARN },
  minimized: { label: "最小化中（録画していません）", className: WARN },
  unsupported: { label: "この環境では使えません", className: muted },
  error: { label: "エラー", className: BAD },
};

const DEFAULT_SETTINGS: RecordSettings = { fps: 60, quality: "standard", speed: "quality" };

/** One choice among a few, as joined buttons. */
const Choice = <T extends string | number>({
  value,
  options,
  onChange,
}: {
  value: T;
  options: { value: T; label: string }[];
  onChange: (v: T) => void;
}) => (
  <div className="flex rounded overflow-hidden border border-[#343845] w-fit">
    {options.map((o) => (
      <button
        key={String(o.value)}
        onClick={() => o.value !== value && onChange(o.value)}
        className={`h-8 px-3 text-sm ${o.value === value ? "bg-[#d9bd82] text-[#121318] font-bold" : "bg-[#2a2d36] text-[#d6d9e2] hover:bg-[#343845]"}`}
      >
        {o.label}
      </button>
    ))}
  </div>
);

const pad = (n: number) => String(n).padStart(2, "0");

/** When a clip was saved: "11/20 21:04:31". */
const savedAt = (clip: Clip) => {
  const d = new Date(clip.saved_at);
  return `${d.getMonth() + 1}/${d.getDate()} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
};

const ReplayPanel: React.FC<{ replayUrl: string | null }> = ({ replayUrl }) => {
  const state = useReplayState();
  const [error, setError] = useState<string>();
  const [copied, setCopied] = useState(false);
  // The clip whose 削除 was clicked once: a second click deletes it.
  const [confirmDelete, setConfirmDelete] = useState<string>();
  const settings = state?.settings ?? DEFAULT_SETTINGS;
  const setSettings = (change: Partial<RecordSettings>) => call("set_replay_settings", { settings: { ...settings, ...change } });

  const call = (cmd: string, args?: Record<string, unknown>) =>
    invoke(cmd, args)
      .then(() => setError(undefined))
      .catch((e) => setError(String(e)));

  const recorder = state?.recorder;
  const recording = recorder?.state === "recording";
  const recorderState = RECORDER_STATE[recorder?.state ?? "off"] ?? { label: recorder?.state ?? "", className: muted };
  const recorderLine = {
    text: `${recorderState.label}${recorder?.error ? `: ${recorder.error}` : ""}`,
    className: recorderState.className,
  };
  const detail = recording
    ? `${recorder?.encoder ?? ""}・${recorder?.capture ?? ""}・${recorder?.audio ? "ゲームの音あり" : "音声なし"}・${recorder?.buffered ?? 0} 秒たまっています`
    : "—";

  const clips = state?.clips ?? [];
  const byFile = new Map(clips.map((c) => [c.file, c]));
  const newestFirst = [...clips].reverse();
  const queue = state?.queue ?? [];
  const playing = state?.playing ?? null;
  const playingClip = playing ? byFile.get(playing.file) : undefined;
  const remaining = playing ? Math.max(0, Math.ceil(playing.duration - playing.position)) : null;
  const progress = playing && playing.duration > 0 ? Math.min(1, playing.position / playing.duration) : 0;
  const clipName = (file: string) => {
    const c = byFile.get(file);
    return c ? `${savedAt(c)}（${c.seconds} 秒）` : file;
  };

  const lastError = error ?? state?.save_error ?? null;

  const copyUrl = async () => {
    if (!replayUrl) return;
    await navigator.clipboard.writeText(replayUrl);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <div className="grid grid-cols-2 gap-3 items-start">
      <div className="space-y-3 min-w-0">
        {/* 録画 */}
        <section className={card}>
          <h2 className={sectionTitle}>録画</h2>
          {/* Turned on and off with the switch above the tabs. */}
          {recorder?.error ? (
            // Shown whole (not cut off): it names what failed.
            <p className={`${recorderLine.className} text-xs break-all select-text`}>{recorderLine.text}</p>
          ) : (
            <Line className={recorderLine.className} title={recorderLine.text}>
              {recorderLine.text}
            </Line>
          )}
          <Line className={`text-xs ${faint}`} title={detail}>
            {detail}
          </Line>
          <div className="mt-3 grid grid-cols-3 gap-2">
            {LENGTHS.map((s) => (
              <button
                key={s}
                onClick={() => call("save_replay", { seconds: s })}
                disabled={!recording || state?.saving}
                className={`${button} h-14 text-base font-bold bg-[#c23a52] text-white hover:bg-[#d4475f] disabled:hover:bg-[#c23a52]`}
              >
                直前 {s} 秒を保存
              </button>
            ))}
          </div>
          <Line className={`mt-2 text-xs ${lastError ? BAD : state?.saving ? WARN : muted}`} title={lastError ?? undefined}>
            {lastError ?? (state?.saving ? "保存しています…" : clips.length ? `最新: ${clipName(clips[clips.length - 1].file)}` : "—")}
          </Line>
          <p className={`mt-1 text-xs ${faint}`}>
            ON の間はゲーム画面の中央（下のスコアボードと左右の選手欄・ミニマップを除いた 16:9、1080p なら 1376×774・60fps）とゲームの音（ボイスチャットや BGM は入りません）を録り続け、ボタンを押した時点から直前の秒数を保存します。Windows 専用。ゲームはボーダーレスかウィンドウモードで表示してください
          </p>
        </section>

        {/* 録画の設定 */}
        <section className={card}>
          <h2 className={sectionTitle}>録画の設定</h2>
          <div className="grid grid-cols-[7rem_1fr] items-center gap-x-2 gap-y-2">
            <span className={muted}>フレームレート</span>
            <Choice
              value={settings.fps}
              options={[
                { value: 60, label: "60fps" },
                { value: 30, label: "30fps（軽い）" },
              ]}
              onChange={(fps) => setSettings({ fps })}
            />
            <span className={muted}>画質</span>
            <Choice
              value={settings.quality}
              options={[
                { value: "high", label: "高画質" },
                { value: "standard", label: "標準" },
                { value: "light", label: "軽量" },
              ]}
              onChange={(quality) => setSettings({ quality })}
            />
            <span className={muted}>エンコード</span>
            <Choice
              value={settings.speed}
              options={[
                { value: "quality", label: "画質優先" },
                { value: "fast", label: "速度優先（軽い）" },
              ]}
              onChange={(speed) => setSettings({ speed })}
            />
          </div>
          <p className={`mt-2 text-xs ${faint}`}>
            画質は 高画質＝最大 24Mbps・標準＝12Mbps・軽量＝6Mbps。ゲームや OBS が重くなるときは、30fps・速度優先・軽量の順に試してください。変えると録画をやり直すため、それまでにたまった分は消えます
          </p>
        </section>

        {/* 再生中 */}
        <section className={card}>
          <h2 className={sectionTitle}>リプレイ画面で再生中</h2>
          <div className="flex items-center gap-4">
            <div className="w-28 shrink-0 text-center">
              <div className={`text-4xl font-bold tabular-nums ${playing ? "text-white" : faint}`}>{remaining ?? "—"}</div>
              <div className={`text-xs ${muted}`}>残り秒数</div>
            </div>
            <div className="flex-1 min-w-0">
              <div className="flex items-center gap-2 min-w-0">
                <span
                  className={`w-14 shrink-0 text-center rounded text-xs font-bold py-0.5 ${
                    playing ? (playing.from_queue ? "bg-[#d9bd82] text-[#121318]" : "bg-[#2f3340] text-white") : "bg-[#2a2d36] text-[#5f6473]"
                  }`}
                >
                  {playing ? (playing.from_queue ? "キュー" : "最新") : "停止"}
                </span>
                <Line className="flex-1 min-w-0" title={playing?.file}>
                  {playing ? (playingClip ? clipName(playing.file) : playing.file) : "再生していません"}
                </Line>
              </div>
              <div className="mt-2 h-2 rounded bg-[#121318] overflow-hidden">
                <div className="h-full bg-emerald-500" style={{ width: `${progress * 100}%` }} />
              </div>
              <Line className={`mt-1 text-xs tabular-nums ${muted}`}>
                {playing ? `${playing.position.toFixed(1)} / ${playing.duration.toFixed(1)} 秒` : "—"}
              </Line>
            </div>
          </div>
        </section>

        {/* OBS */}
        <section className={card}>
          <h2 className={sectionTitle}>OBS のブラウザソース（リプレイ）</h2>
          {replayUrl ? (
            <div className="flex items-center gap-2 min-w-0">
              <code className={`flex-1 min-w-0 h-8 leading-8 truncate ${code}`} title={replayUrl}>
                {replayUrl}
              </code>
              <button onClick={copyUrl} className={`${grey} w-32`}>
                {copied ? "コピーしました" : "URL をコピー"}
              </button>
              <button onClick={() => openUrl(replayUrl)} className={`${grey} w-32`}>
                ブラウザで開く
              </button>
            </div>
          ) : (
            <Line className={BAD}>Viewer サーバーを起動できませんでした</Line>
          )}
          <p className={`mt-2 text-xs ${faint}`}>
            幅 1920・高さ 1080 で追加し、「シーンがアクティブになったときにブラウザを更新」を ON、「表示されていないときにソースをシャットダウン」を OFF にしてください。読み込むたびに、キューがあればキューを順に、なければ最新の保存動画を再生し、別のシーンに切り替えても最後まで再生します
          </p>
        </section>
      </div>

      <div className="space-y-3 min-w-0">
        {/* 再生キュー */}
        <section className={card}>
          <div className="flex items-center justify-between">
            <h2 className={sectionTitle}>再生キュー</h2>
            <button onClick={() => call("clear_replay_queue")} disabled={!queue.length} className={`${grey} w-32 mb-2`}>
              キューを空にする
            </button>
          </div>
          <ol className="h-44 overflow-y-auto border border-[#2a2d36] rounded">
            {queue.map((file, i) => {
              const now = playing?.from_queue && i === 0 && playing.file === file;
              return (
                <li key={`${i}:${file}`} className={`flex items-center gap-2 px-3 h-9 ${i % 2 === 0 ? "bg-[#1b1d23]" : "bg-[#17191e]"}`}>
                  <span className={`w-6 shrink-0 tabular-nums ${muted}`}>{i + 1}</span>
                  <Line className={`flex-1 min-w-0 ${now ? GOOD : ""}`} title={file}>
                    {now ? "▶ " : ""}
                    {clipName(file)}
                  </Line>
                  <button onClick={() => call("remove_replay_from_queue", { index: i })} className={`${grey} w-16 h-7`}>
                    外す
                  </button>
                </li>
              );
            })}
            {!queue.length && <li className={`px-3 py-2 ${faint}`}>キューは空です（リプレイ画面は最新の保存動画を再生します）</li>}
          </ol>
          <p className={`mt-2 text-xs ${faint}`}>再生し終わった動画はキューから外れます。すべて再生すると空になります</p>
        </section>

        {/* 保存した動画 */}
        <section className={card}>
          <div className="flex items-center justify-between">
            <h2 className={sectionTitle}>保存した動画（{clips.length}）</h2>
            <button onClick={() => call("open_replay_folder")} className={`${grey} w-32 mb-2`} title={state?.folder}>
              フォルダーを開く
            </button>
          </div>
          <ul className="h-80 overflow-y-auto border border-[#2a2d36] rounded">
            {newestFirst.map((c, i) => {
              const now = playing?.file === c.file;
              const queued = queue.filter((f) => f === c.file).length;
              return (
                <li key={c.file} className={`flex items-center gap-2 px-3 h-9 ${now ? "bg-emerald-500/10" : i % 2 === 0 ? "bg-[#1b1d23]" : "bg-[#17191e]"}`}>
                  <span className={`w-5 shrink-0 ${GOOD}`}>{now ? "▶" : ""}</span>
                  <span className="w-36 shrink-0 tabular-nums">{savedAt(c)}</span>
                  <span className={`w-14 shrink-0 tabular-nums ${muted}`}>{c.seconds} 秒</span>
                  <Line className={`flex-1 min-w-0 text-xs ${now ? GOOD : faint}`}>
                    {now && remaining !== null ? `再生中・残り ${remaining} 秒` : i === 0 ? "最新" : ""}
                    {queued ? `${now || i === 0 ? "・" : ""}キューに ${queued} 件` : ""}
                  </Line>
                  <button onClick={() => call("enqueue_replay", { file: c.file })} className={`${grey} w-28 h-7`}>
                    キューに追加
                  </button>
                  <button
                    onClick={() => {
                      if (confirmDelete === c.file) {
                        setConfirmDelete(undefined);
                        call("delete_replay", { file: c.file });
                      } else {
                        setConfirmDelete(c.file);
                      }
                    }}
                    onMouseLeave={() => confirmDelete === c.file && setConfirmDelete(undefined)}
                    className={`${button} w-24 h-7 ${
                      confirmDelete === c.file ? "bg-rose-600 text-white hover:bg-rose-500" : "bg-[#2a2d36] text-rose-300 hover:bg-[#343845]"
                    }`}
                  >
                    {confirmDelete === c.file ? "本当に削除" : "削除"}
                  </button>
                </li>
              );
            })}
            {!clips.length && <li className={`px-3 py-2 ${faint}`}>まだ保存した動画はありません</li>}
          </ul>
        </section>
      </div>
    </div>
  );
};

export default ReplayPanel;
