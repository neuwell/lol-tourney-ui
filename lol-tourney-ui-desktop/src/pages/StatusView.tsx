import { invoke } from "@tauri-apps/api/core";
import React, { useRef, useState } from 'react'

const StatusView: React.FC = () => {
    const [rows, setRows] = useState<JSX.Element[]>();
    const [time, setTime] = useState<number>(0);
    const [drakeTime, setDrakeTime] = useState<number>(300);
    const [baronName, setBaronName] = useState<string>();
    const [baronTime, setBaronTime] = useState<number>(330);
    const [autoUpdate, setAutoUpdate] = useState<boolean>(false);
    const delay = 5000;
    const intervalRef = useRef<number>();
    const timerRef = useRef<number>();

    const getEvents = async () => {
      const events: Events = await invoke("events", {});
      console.log(events)
      const items = events.events.map((e) =>
        <tr key={e.eventID}>
          <td>{e.eventID}</td>
          <td>{e.eventName}</td>
          <td>{e.eventTime}</td>
        </tr>
    
      );
      setRows(items);
    }

    const  getGameStatus = async () => {
      const res: GameStatus = await invoke("game_status", {});
      setTime(res.game_stats.gameTime)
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
        setTime(prev => prev + 1)
        setDrakeTime(prev => prev - 1)
        setBaronTime(prev => prev - 1)
      }, 1000);
      setAutoUpdate(true)
    }

    const autoSwitchOff = () => {
      clearInterval(intervalRef.current);
      clearInterval(timerRef.current);
      setAutoUpdate(false)

      // reset the values
      // setRows([])
    }

    const formatTime = (seconds: number): string => {
      const minutes = Math.floor(seconds / 60);  // 分の部分
      const remainingSeconds = seconds % 60;    // 秒の部分
      return `${minutes}:${remainingSeconds.toString().padStart(2, '0')}`;
    }

    return (
      <div>
        <div><button onClick={ () => autoUpdate ? autoSwitchOff() : autoSwitchOn() }>Auto Switch</button>: { autoUpdate ? "ON" : "OFF"}</div>
        <div>
        <p>Game Time</p>
          <p>{time}</p>
        </div>
        <div>
          <p>Next Drake Status</p>
          <p>{formatTime(drakeTime)}</p>
        </div>
        <div>
          <p>Next Baron Status</p>
          <p>{baronName}</p>
          <p>{formatTime(baronTime)}</p>
        </div>
        <div >
          <table cellSpacing='0'>
          <thead>
              <tr>
                <th>ID</th>
                <th>イベント名</th>
                <th>発生時間</th>
              </tr>
            </thead>
            <tbody>
              {rows}
            </tbody> 
          </table>
        </div>
        <hr />
      </div>
    );
};

export default StatusView;