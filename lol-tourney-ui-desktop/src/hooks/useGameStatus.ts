import { invoke } from "@tauri-apps/api/core";
import { useRef, useState } from "react";
// import baronBackgroundImage from "../assets/background/baron.jpg";

export const useGameStatus = () => {
  const [rows, setRows] = useState<GameEvent[]>();
  const [gametime, setGameTime] = useState<number>(0);
  const [drakeTime, setDrakeTime] = useState<number>(300);
  const [baronName, setBaronName] = useState<string>("Grab");
  const [baronTime, setBaronTime] = useState<number>(330);
  const [autoUpdate, setAutoUpdate] = useState<boolean>(false);
  const delay = 5000;
  const intervalRef = useRef<number>();
  const timerRef = useRef<number>();

  const getEvents = async () => {
    const events: GameEvents = await invoke("events", {});
    setRows(events.events);
  }

  const getGameStatus = async () => {
    const res: GameStatus = await invoke("game_status", {});
    setGameTime(res.game_stats.gameTime)
    setDrakeTime(res.next_drake_status.respawn_time - res.game_stats.gameTime)
    setBaronName(res.next_baron_status.name)
    setBaronTime(res.next_baron_status.respawn_time - res.game_stats.gameTime)
  }

  const autoSwitchOn = () => {
    intervalRef.current = setInterval(() => {
      try {
        getEvents()
        getGameStatus()
      } catch (error) {
        console.log(error)
      }
    }, delay);
    timerRef.current = setInterval(() => {
      setGameTime(prev => prev + 1)
      setDrakeTime(prev => prev - 1)
      setBaronTime(prev => prev - 1)
    }, 1000);
    setAutoUpdate(true)
  }

  const autoSwitchOff = () => {
    clearInterval(intervalRef.current);
    clearInterval(timerRef.current);
    setAutoUpdate(false)
  }

  const formatTime = (seconds: number): string => {
    const minutes = Math.floor(seconds / 60);  // 分の部分
    const remainingSeconds = seconds % 60;    // 秒の部分
    return `${minutes}:${remainingSeconds.toString().padStart(2, '0')}`;
  }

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
  }
}