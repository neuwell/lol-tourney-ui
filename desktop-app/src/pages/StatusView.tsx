import { invoke } from '@tauri-apps/api';
import React, { useEffect, useState } from 'react'

const StatusView: React.FC = () => {
    const [rows, setRows] = useState<JSX.Element[]>();

    async function getEvents() {
      // Learn more about Tauri commands at https://tauri.app/v1/guides/features/command
      const events: Events = await invoke("status", {});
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

    return (
        <div>
        <button onClick={getEvents}>Get Events</button>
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
    );
};

export default StatusView;