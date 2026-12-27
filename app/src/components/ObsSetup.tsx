import React, { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { BAD, button, code, faint, GOOD, grey, Line, muted, WARN } from "./panel";

/*
 * 「OBS を設定する」 (設定 tab): saves the files that set up OBS in a folder
 * of the user's choice (src-tauri/src/obs_files.rs), then says how to import
 * them. In a window of its own over the panel, so nothing shifts.
 */

const Step: React.FC<{ n: number; children: React.ReactNode }> = ({ n, children }) => (
  <li className="flex gap-2.5">
    <span className="w-5 h-5 shrink-0 rounded-full bg-[#2f3340] text-xs font-bold leading-5 text-center">{n}</span>
    <span className="min-w-0">{children}</span>
  </li>
);

const ObsSetup: React.FC<{ onClose: () => void }> = ({ onClose }) => {
  const [folder, setFolder] = useState<string>();
  /** The file to import, once saved. */
  const [saved, setSaved] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState<string>();
  const dialog = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    dialog.current?.showModal();
    invoke<string>("obs_files_folder").then(setFolder).catch((e) => setError(String(e)));
  }, []);

  /** Runs a command with the buttons off; its error shows until the next one. */
  const run = async (what: () => Promise<void>) => {
    setBusy(true);
    setError(undefined);
    await what().catch((e) => setError(String(e)));
    setBusy(false);
  };
  const pick = () =>
    run(async () => {
      const picked = await invoke<string | null>("pick_obs_files_folder", { folder: folder ?? "" });
      if (!picked) return;
      setFolder(picked);
      setSaved(undefined);
    });
  const save = () => run(async () => setSaved(await invoke<string>("write_obs_files", { folder })));
  const copy = () =>
    run(async () => {
      await navigator.clipboard.writeText(saved!);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    });

  return (
    <dialog
      ref={dialog}
      onClose={onClose}
      aria-labelledby="obs-setup-title"
      className="m-auto w-[40rem] max-h-[calc(100vh-2rem)] overflow-y-auto rounded-lg border border-[#343845] bg-[#1b1d23] p-5 text-sm text-[#e6e8ee] backdrop:bg-black/60"
    >
      <h2 id="obs-setup-title" className="text-base font-bold">
        OBS を設定する
      </h2>
      <p className={`mt-1 ${muted}`}>
        バンピック・インゲーム・リプレイ・リザルトの 4 つのシーンが入ったファイルと、リプレイの背景、スティンガー（場面転換の動画）を保存します。
      </p>

      <h3 className="mt-4 font-semibold">1. ファイルを保存する</h3>
      <div className="mt-2 flex items-center gap-2">
        <code className={`flex-1 min-w-0 h-8 leading-8 truncate ${code}`} title={folder}>
          {folder ?? ""}
        </code>
        <button onClick={pick} disabled={busy} className={`${grey} w-32`}>
          保存先を選ぶ
        </button>
        <button
          onClick={save}
          disabled={busy || !folder}
          className={`${button} w-24 font-bold bg-emerald-600 text-white hover:bg-emerald-500 disabled:hover:bg-emerald-600`}
        >
          保存
        </button>
      </div>
      <p className={`mt-1.5 text-xs ${WARN}`}>OBS はこの場所のファイルを使い続けます。保存したあとは、移動や削除をしないでください。</p>
      <Line className={`mt-1 text-xs ${error ? BAD : saved ? GOOD : faint}`} title={error}>
        {error ?? (saved ? "保存しました。次は OBS で読み込んでください" : "")}
      </Line>

      <div className={saved ? "" : "opacity-40"}>
        <h3 className="mt-3 font-semibold">2. OBS で読み込む</h3>
        <ol className="mt-2 space-y-1.5">
          <Step n={1}>OBS のメニュー「シーンコレクション」→「インポート」を開く</Step>
          <Step n={2}>
            「追加」（または「参照...」）で、保存した <code className={code}>LOL TOURNEY UI.json</code> を選び、「インポート」を押す
          </Step>
          <Step n={3}>もう一度「シーンコレクション」を開き、「LOL TOURNEY UI」を選んで切り替える</Step>
        </ol>
        <div className="mt-3 flex gap-2">
          <button onClick={() => run(() => invoke("open_obs_files_folder"))} disabled={busy || !saved} className={`${grey} w-36`}>
            フォルダーを開く
          </button>
          <button onClick={copy} disabled={busy || !saved} className={`${grey} w-44`}>
            {copied ? "コピーしました" : "ファイルの場所をコピー"}
          </button>
        </div>
        <ul className={`mt-3 list-disc pl-5 space-y-0.5 text-xs ${muted}`}>
          <li>今の OBS のシーンは、別のシーンコレクションとしてそのまま残ります</li>
          <li>PC の音（ゲームの音など）は入ります。マイクは入っていないので、使うときは OBS で追加してください</li>
          <li>OBS の「設定」→「映像」の基本解像度は 1920×1080 にしてください</li>
        </ul>
      </div>

      <h3 className="mt-4 font-semibold">
        3. このアプリからシーンを切り替える<span className={`ml-2 text-xs font-normal ${muted}`}>任意</span>
      </h3>
      <p className={`mt-1 ${muted}`}>
        OBS の「ツール」→「WebSocket サーバー設定」でサーバーを有効にし、パスワードを「OBS 連携」の欄に入れて、一番上の「OBS 連携」を ON にします。
      </p>
      <div className="mt-4 flex justify-end">
        <button onClick={() => dialog.current?.close()} className={`${grey} w-24`}>
          閉じる
        </button>
      </div>
    </dialog>
  );
};

export default ObsSetup;
