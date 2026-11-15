import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import type { GameEvent } from "../bindings/GameEvent";
import type { GameEvents } from "../bindings/GameEvents";
import type { GameStatus } from "../bindings/GameStatus";

export const useGameStatus = () => {
  const [rows, setRows] = useState<GameEvent[]>();
  const [gametime, setGameTime] = useState<number>(0);
  const [drakeTime, setDrakeTime] = useState<number>(300);
  const [baronName, setBaronName] = useState<string>("Grub");
  const [baronTime, setBaronTime] = useState<number>(330);
  const [autoUpdate, setAutoUpdate] = useState<boolean>(false);
  const delay = 5000;
  const intervalRef = useRef<number>();
  const timerRef = useRef<number>();

  const refresh = async () => {
    try {
      const [events, res] = await Promise.all([
        invoke<GameEvents>("events"),
        invoke<GameStatus>("game_status"),
      ]);
      setRows(events.events);
      setGameTime(res.game_stats.gameTime);
      setDrakeTime(res.next_drake_status.respawn_time - res.game_stats.gameTime);
      setBaronName(res.next_baron_status.name);
      setBaronTime(res.next_baron_status.respawn_time - res.game_stats.gameTime);
    } catch (error) {
      console.warn("failed to fetch game status:", error);
    }
  };

  const autoSwitchOn = () => {
    // Already running: don't stack a second set of timers.
    if (intervalRef.current !== undefined) return;
    refresh();
    intervalRef.current = setInterval(refresh, delay);
    timerRef.current = setInterval(() => {
      setGameTime(prev => prev + 1);
      setDrakeTime(prev => prev - 1);
      setBaronTime(prev => prev - 1);
    }, 1000);
    setAutoUpdate(true);
  };

  const autoSwitchOff = () => {
    clearInterval(intervalRef.current);
    clearInterval(timerRef.current);
    intervalRef.current = undefined;
    timerRef.current = undefined;
    setAutoUpdate(false);
  };

  // Stop the timers when the component unmounts.
  useEffect(() => autoSwitchOff, []);

  const formatTime = (seconds: number, is_live: boolean = false): string => {
    const whole = Math.floor(seconds);
    const minutes = Math.floor(whole / 60);
    const remainingSeconds = whole % 60;

    if (is_live && whole <= 0) {
      return 'LIVE';
    }

    return `${minutes}:${remainingSeconds.toString().padStart(2, '0')}`;
  };

  return {
    autoUpdate,
    autoSwitchOn,
    autoSwitchOff,
    rows,
    formatTime,
    gametime,
    drakeTime,
    baronName,
    baronTime,
  };
};
