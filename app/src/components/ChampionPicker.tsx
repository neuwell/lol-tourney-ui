import React, { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Pick } from "../bindings/Pick";
import type { PlayerView } from "../bindings/PlayerView";
import type { ViewState } from "../bindings/ViewState";
import { championImage, useDataDragonVersion } from "../hooks/useDataDragonVersion";
import { BAD, card, GOOD, grey, Hint, Line, muted, sectionTitle, type Side, sideText, Toggle, WARN } from "./panel";

/*
 * Picking a champion by hand: the game's camera goes to them and its status
 * shows at the bottom left, until another is picked or オートに戻す leaves the
 * camera to the game again. Blue above red, in lane order, as in the game, and
 * with the game's own keys (while this window has the focus).
 */

const LANES = ["TOP", "JG", "MID", "BOT", "SUP"];

const KEYS: Record<Side, string[]> = { blue: ["1", "2", "3", "4", "5"], red: ["Q", "W", "E", "R", "T"] };

const ring: Record<Side, string> = { blue: "border-[#2f6fc4]", red: "border-[#c23a52]" };

/** `children`: the automatic status (GameStatus.tsx), which runs only while nobody is picked: dimmed while one is. */
const ChampionPicker: React.FC<{ state?: ViewState; viewerUrl?: string | null; children?: React.ReactNode }> = ({
  state,
  viewerUrl,
  children,
}) => {
  const version = useDataDragonVersion();
  const [wanted, setWanted] = useState(true);
  const [error, setError] = useState<string>();
  const pick = state?.spectator.pick ?? null;
  const cameraKeys = state?.spectator.camera_keys ?? true;
  const keyError = cameraKeys ? (state?.spectator.key_error ?? null) : null;
  const camera = pick?.camera ?? wanted;
  const playing = !!state?.tracking && !!state.connected;
  const roster = state?.game?.roster;

  const send = (next: Pick | null) =>
    invoke("set_pick", { pick: next })
      .then(() => setError(undefined))
      .catch((e) => setError(String(e)));
  const choose = (side: Side, i: number) => {
    const p = roster?.[side][i];
    if (p && playing) send({ side, champion: p.champion, camera });
  };
  // The listener stays; what it calls is the latest.
  const chooseRef = useRef(choose);
  useEffect(() => {
    chooseRef.current = choose;
  });
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.repeat || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
      if (e.target instanceof Element && e.target.closest("input, select, textarea")) return;
      // By the key's place, so a Japanese input mode doesn't matter.
      const key = e.code.replace(/^(Key|Digit|Numpad)/, "");
      for (const side of ["blue", "red"] as const) {
        const i = KEYS[side].indexOf(key);
        if (i >= 0) chooseRef.current(side, i);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  const follow = (on: boolean) => {
    setWanted(on);
    if (pick) send({ ...pick, camera: on });
  };
  // The images come from the app's server, which isn't where this window is loaded from.
  const image = (p: PlayerView) => (viewerUrl ? new URL(championImage(version, p.champion_key), viewerUrl).href : undefined);

  const row = (side: Side) => (
    <div className="grid grid-cols-5 gap-1.5">
      {LANES.map((lane, i) => {
        const p = roster?.[side][i];
        const picked = !!p && pick?.side === side && pick.champion === p.champion;
        return (
          <button
            key={lane}
            disabled={!p || !playing}
            aria-pressed={picked}
            title={p && `${p.champion}（${p.name}）`}
            onClick={() => choose(side, i)}
            className={`relative min-w-0 rounded-md border-2 px-1 pt-1 pb-0.5 transition-colors disabled:opacity-40 ${
              picked ? "border-[#d9bd82] bg-[#d9bd82]/20" : `${ring[side]} bg-[#121318] enabled:hover:bg-[#23262e]`
            }`}
          >
            {/* The key and the lane either side of the portrait, the name under it. */}
            <kbd className="absolute top-1 left-1 w-5 h-5 rounded bg-[#2a2d36] font-sans text-xs font-bold leading-5 text-[#e6e8ee]">
              {KEYS[side][i]}
            </kbd>
            <span className={`absolute top-1 right-1 text-[11px] font-semibold leading-5 ${sideText[side]}`}>{lane}</span>
            <span className="relative block mx-auto w-9 h-9 min-[1250px]:w-10 min-[1250px]:h-10 rounded overflow-hidden bg-[#2a2d36]">
              {p && image(p) && <img src={image(p)} alt="" className={`w-full h-full ${p.is_dead ? "grayscale opacity-50" : ""}`} />}
              {p?.is_dead && (
                <span className="absolute inset-0 flex items-center justify-center text-base font-bold text-white">
                  {Math.ceil(p.respawn_timer)}
                </span>
              )}
            </span>
            <span className="block h-4 text-xs leading-4 truncate">{p?.champion ?? "—"}</span>
          </button>
        );
      })}
    </div>
  );

  return (
    <section className={card}>
      <div className="flex items-baseline justify-between gap-2">
        <h2 className={`${sectionTitle} flex items-center gap-1.5 shrink-0`}>
          チャンピオンの選択
          <Hint>
            押したチャンピオンにカメラを合わせ、ゲームの左下にステータスを出します。「オートに戻す」を押すまで保ちます（ゲーム側で別のチャンピオンを選んでも戻ります）。カメラはその人の後ろ上から追いかけます。ゲームのオートカメラが裏で動いていると取り戻されますが、そのたびに選び直し、上の「設定のヒント」で知らせます。ゲームの左下の操作パネルでオートカメラを外してください。戻しても自動で動かないときは、ゲームで D キー（オートカメラ）を押してください。キーボードの 1〜5（Blue）と Q〜T（Red）でも選べます（この画面を操作しているときだけ。文字の入力中は効きません）。倒れている間は選べず、復活すると選び直します
          </Hint>
        </h2>
        <Line
          className={`text-xs min-w-0 ${error ? BAD : keyError ? WARN : pick ? GOOD : muted}`}
          title={error ?? keyError ?? undefined}
        >
          {error ??
            (keyError ? `ゲームにキーを送れません: ${keyError}` : null) ??
            (pick
              ? `${pick.champion} を表示中（自動表示は休み）`
              : state?.spectator.cycle_status
                ? "オート（自動表示中）"
                : "オート")}
        </Line>
      </div>
      <div className="space-y-1.5">
        {row("blue")}
        {row("red")}
      </div>
      {/* One row; the switches go under the button in a narrow window. */}
      <div className="mt-2 flex flex-wrap items-center justify-end gap-x-2 gap-y-1.5">
        <button
          onClick={() => send(null)}
          disabled={!playing}
          className={`${grey} flex-1 !shrink min-w-32 !h-9 font-bold ${pick ? "!bg-[#d9bd82] !text-[#14151a]" : ""}`}
        >
          オートに戻す
        </button>
        <div className="flex shrink-0 items-center gap-2">
          <span className={`${muted} shrink-0 text-xs`}>カメラも動かす</span>
          <Toggle on={camera} onClick={() => follow(!camera)} className="w-12 shrink-0" />
          <Hint align="right">OFF にすると、カメラはそのままで、左下のステータスだけを切り替えます</Hint>
        </div>
        <div className="flex shrink-0 items-center gap-2">
          <span className={`${muted} shrink-0 text-xs`}>ゲームのカメラキー（S／D）</span>
          <Toggle
            on={cameraKeys}
            onClick={() => invoke("set_camera_keys", { on: !cameraKeys }).catch((e) => setError(String(e)))}
            className="w-12 shrink-0"
          />
          <Hint align="right">
            ON の間、カメラを動かして選んだときにゲームへ S キー（マニュアルカメラ）を送り、オートカメラに取り戻されないようにします。「オートに戻す」では D キー（オートカメラ）を送ります。キーを送る瞬間だけゲームのウィンドウを前面に出し、すぐこの画面に戻します（その間に打った文字はゲームに入ることがあります）。ゲームでキー設定を変えているときは OFF にしてください
          </Hint>
        </div>
      </div>
      {children && (
        <div className={`mt-2 pt-2 border-t border-[#2a2d36] transition-opacity ${pick ? "opacity-50" : ""}`}>{children}</div>
      )}
    </section>
  );
};

export default ChampionPicker;
