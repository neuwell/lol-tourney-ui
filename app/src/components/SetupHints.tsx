import React, { useEffect, useRef, useState } from "react";
import type { ObsState } from "../bindings/ObsState";
import type { RecorderStatus } from "../bindings/RecorderStatus";
import type { ViewState } from "../bindings/ViewState";
import { ROLES } from "./ObsPanel";
import { faint, Hint, Line, WARN } from "./panel";

/*
 * 設定のヒント: under the switches at the top of the Control Panel, what to
 * do when some data isn't coming in (a switch that is off, the Replay API,
 * the scoreboard's gold...). Only the first thing to fix in each chain is
 * shown: without the game there is nothing to say about its gold.
 *
 * At most four hints hold at once (game or screen reading, Replay API or
 * League client, recorder, OBS), so the area is always four lines high and
 * nothing below moves when they come and go.
 */

type SetupHint = {
  id: string;
  /** What isn't coming in. */
  title: string;
  /** What to do, on one line. */
  action: string;
  /** More, in the "?". */
  detail: string;
  /** Shown at once: a switch that is off, not something that may be passing. */
  now?: boolean;
};

const ROWS = 4;
/** A problem shows once it has lasted this long: one misread or a loading screen isn't one. */
const LASTING_MS = 5000;

const LANGUAGE = { japanese: "日本語", english: "英語" } as const;

/** The game's connection, then what the screen reading gives (the gold). */
const gameHint = (state: ViewState): SetupHint | null => {
  const { ocr, game } = state;
  if (!state.connected || !game) {
    return {
      id: "game",
      title: "ゲームに未接続",
      action: "試合の観戦を始めてください（自動でつながります）",
      detail: "観戦中なのにつながらないときは、このアプリとゲームが同じ PC で動いているか確かめてください。",
    };
  }
  if (!ocr.enabled) {
    return {
      id: "ocr-off",
      title: "ゴールドを読み取っていません",
      action: "上の「画面の読み取り」を ON にしてください",
      detail: "OFF の間、ゴールドはアイテムの価格の合計で代用し、ドラゴンやバロンの獲得は自動で記録されません。",
      now: true,
    };
  }
  if (ocr.state === "unsupported") return null; // nothing to do about it here
  if (ocr.state === "no-window") {
    return {
      id: "window",
      title: "ゲーム画面が見つかりません",
      action: "ゲームのウィンドウを最小化せずに表示してください",
      detail: "ゲームはボーダーレスかウィンドウモードで、このアプリと同じ PC に表示してください。",
    };
  }
  const error = ocr.scoreboard_error ?? (ocr.state === "error" ? ocr.error : null);
  if (error?.includes("isn't installed")) {
    const language = LANGUAGE[ocr.language];
    return {
      id: "ocr-language",
      title: `${language}の OCR がありません`,
      action: `Windows の「時刻と言語」→「言語」で${language}を追加してください`,
      detail: "ゲームの言語が違うときは、「設定」タブの「ゲームの言語」を合わせてください。",
    };
  }
  if (error) {
    return {
      id: "ocr-error",
      title: "画面を読み取れません",
      action: "ゲームをボーダーレスかウィンドウモードにしてください",
      detail: `エラーの内容: ${error}`,
    };
  }
  // The clean screen hides the scoreboard on purpose.
  if (state.spectator.clean_wanted || state.spectator.clean) return null;
  const players = Math.min(10, game.roster.blue.length + game.roster.red.length);
  if (ocr.scoreboard_rows !== null && ocr.scoreboard_rows < players) {
    return {
      id: "gold",
      title: `ゴールドを読めません（${ocr.scoreboard_rows} / ${players} 人）`,
      action: "観戦画面で X キーを押し、下部のスコアボードをゴールド表示にしてください",
      detail:
        "それでも読めないときは、下部のスコアボードが表示されているか、ほかのウィンドウが重なっていないか、ゲームが 1920×1080・HUD の大きさが標準か、ボーダーレスかウィンドウモードかを確かめてください。",
    };
  }
  return null;
};

/** OBS, once its switch is on: the connection, then the scenes. */
const obsHint = (obs: ObsState | undefined): SetupHint | null => {
  if (!obs?.enabled) return null;
  if (!obs.connected) {
    if (!obs.error) return null; // still connecting
    if (obs.error.includes("パスワード")) {
      return {
        id: "obs-password",
        title: obs.has_password ? "OBS のパスワードが違います" : "OBS のパスワードが未入力です",
        action: "「設定」タブの「OBS 連携」にパスワードを入れてください",
        detail: "パスワードは、OBS の「ツール」→「WebSocket サーバー設定」→「接続情報を表示」で確かめられます。",
        now: true,
      };
    }
    return {
      id: "obs",
      title: "OBS につながりません",
      action: "OBS の「ツール」→「WebSocket サーバー設定」でサーバーを有効にしてください",
      detail: `OBS（28 以降）がこの PC で起動しているか、ポート（今は ${obs.port}）が OBS と同じかも確かめてください。つながるまで自動で試し続けます。エラーの内容: ${obs.error}`,
      now: true,
    };
  }
  const missing = ROLES.filter(({ role }) => !obs.scenes.includes(obs.roles[role])).map(({ label }) => label);
  if (missing.length) {
    return {
      id: "obs-scenes",
      title: `OBS にシーンがありません（${missing.join("・")}）`,
      action: "「設定」タブの「OBS を設定する」で用意するか、下の欄で選び直してください",
      detail: "各画面に当たる OBS のシーンを選んでください。「OBS を設定する」のファイルを読み込んだときは、OBS のシーンコレクションを「LOL TOURNEY UI」に切り替えてください。使わない画面のシーンは、なくてもかまいません。",
    };
  }
  return null;
};

const currentHints = (state: ViewState, recorder: RecorderStatus | undefined): SetupHint[] => {
  if (!state.tracking) {
    return [
      {
        id: "tracking-off",
        title: "データを取得していません",
        action: "上の「データ取得」を ON にしてください",
        detail: "ON にすると、ゲームと League クライアントに自動でつながります。",
        now: true,
      },
    ];
  }
  const hints = [gameHint(state)];
  if (state.spectator.pick && state.spectator.taken_back > 0) {
    hints.push({
      id: "auto-camera",
      title: `オートカメラが動いています（${state.spectator.taken_back} 回、選び直しました）`,
      action: "ゲーム画面の左下の「オートカメラ」を、手動のカメラに切り替えてください",
      detail:
        "チャンピオンを選んでいても、ゲームのオートカメラが裏で動いていると、カメラと選択を取り戻されます。そのたびにアプリが選び直すので表示は保ちますが、左下のステータスが一瞬消え、カメラが揺れます。毎回オートカメラなしで始めるには、game.cfg の [Replay] に EnableDirectedCamera=0 を書き、ゲームを開き直してください（ほかのアプリで使われている設定で、このアプリでは実機未確認です）。",
      now: true,
    });
  } else if (state.connected && !state.spectator.available) {
    hints.push({
      id: "replay-api",
      title: "観戦画面を操作できません",
      action: "game.cfg の [General] に EnableReplayApi=1 を書き、ゲームを開き直してください",
      detail:
        "game.cfg は、LoL をインストールしたフォルダの Config にあります（例: C:\\Riot Games\\League of Legends\\Config\\game.cfg）。Replay API が使えるのは観戦中とリプレイだけです。UI 自動設定・クリーン画面・視界の広さに使います。",
    });
  }
  if (!state.connected && !state.lcu.connected) {
    hints.push({
      id: "lcu",
      title: "バンピックを取得できません",
      action: "この PC で League クライアントを起動し、ログインしてください",
      detail: "バンピックは、カスタム試合のロビーに観戦者として参加すると取得できます。",
    });
  }
  if (recorder?.enabled && recorder.state === "minimized") {
    hints.push({
      id: "minimized",
      title: "リプレイ録画が止まっています",
      action: "最小化したゲームのウィンドウを元に戻してください",
      detail: "ゲームのウィンドウを録画しているので、最小化している間は録画できません。",
    });
  }
  return hints.filter((h) => h !== null);
};

/** Those of `hints` that have held for `LASTING_MS` (or show at once). */
const useLasting = (hints: SetupHint[]): SetupHint[] => {
  const since = useRef(new Map<string, number>());
  const [lasting, setLasting] = useState<string[]>([]);
  const ids = hints.map((h) => h.id).join(" ");
  useEffect(() => {
    const current = ids ? ids.split(" ") : [];
    const start = performance.now();
    for (const id of [...since.current.keys()]) {
      if (!current.includes(id)) since.current.delete(id);
    }
    for (const id of current) {
      if (!since.current.has(id)) since.current.set(id, start);
    }
    const left = (id: string) => LASTING_MS - (performance.now() - since.current.get(id)!);
    const update = () => setLasting(current.filter((id) => left(id) <= 0));
    update();
    const timers = current.filter((id) => left(id) > 0).map((id) => setTimeout(update, left(id) + 20));
    return () => timers.forEach(clearTimeout);
  }, [ids]);
  return hints.filter((h) => h.now || lasting.includes(h.id));
};

const SetupHints: React.FC<{ state: ViewState | undefined; recorder: RecorderStatus | undefined; obs: ObsState | undefined }> = ({
  state,
  recorder,
  obs,
}) => {
  const hints = useLasting(state ? [...currentHints(state, recorder), obsHint(obs)].filter((h) => h !== null) : []).slice(0, ROWS);
  return (
    <div className="mt-2 pt-2 border-t border-[#2a2d36] flex gap-2">
      <span className={`shrink-0 text-xs leading-5 ${hints.length ? WARN : faint}`}>設定のヒント:</span>
      <ul className="flex-1 min-w-0 h-20" aria-live="polite">
        {hints.map((h) => (
          <li key={h.id} className="flex items-center gap-2 h-5">
            <Line className="min-w-0" title={`${h.title}: ${h.action}`}>
              <span className={`font-semibold ${WARN}`}>{h.title}</span>
              <span className="ml-2">{h.action}</span>
            </Line>
            <Hint align="right">{h.detail}</Hint>
          </li>
        ))}
        {state && hints.length === 0 && <li className={`text-xs leading-5 ${faint}`}>対応が必要な設定は見つかっていません</li>}
      </ul>
    </div>
  );
};

export default SetupHints;
