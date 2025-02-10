import { invoke } from "@tauri-apps/api/core";
import React, { useRef, useState } from 'react'

const StatusView: React.FC = () => {
    const [rows, setRows] = useState<JSX.Element[]>();
    const [stats, setStats] = useState<Stats>();
    const [time, setTime] = useState<number>(0);
    const [autoUpdate, setAutoUpdate] = useState<boolean>(false);
    const delay = 5000;
    const intervalRef = useRef<number>();
    const timerRef = useRef<number>();

    const  getStats = async () => {
      const res: Stats = await invoke("stats", {});
      setStats(res)
      setTime(res.gameTime)
    }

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
    
    const autoSwitchOn = () => {
      intervalRef.current = setInterval(() => {
        getStats()
        getEvents()
      }, delay);
      timerRef.current = setInterval(() => {
        setTime(prev => prev + 1)
      }, 1000);
      setAutoUpdate(true)
    }

    const autoSwitchOff = () => {
      clearInterval(intervalRef.current);
      clearInterval(timerRef.current);
      setAutoUpdate(false)

      // reset the values
      setRows([])
      setStats(undefined)
    }

    return (
      <div>
        <div>
          <p>{stats?.gameTime}</p>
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
        <div>経過時間: {time}</div>
        <div><button onClick={ () => autoUpdate ? autoSwitchOff() : autoSwitchOn() }>Auto Switch</button>: { autoUpdate ? "ON" : "OFF"}</div>
      </div>
    );
};

export default StatusView;