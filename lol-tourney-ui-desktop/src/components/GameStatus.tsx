import React from 'react'
import { emit } from '@tauri-apps/api/event';
import { useGameStatus } from "../hooks/useGameStatus";

const GameStatus: React.FC = () => {
    const {
      autoUpdate,
      autoSwitchOn,
      autoSwitchOff,
      rows,
      formatTime,
      gametime,
      drakeTime,
      baronName,
      baronTime,
     } = useGameStatus();

    const handleClick = async () => {
      let eventName = "auto_switch_off"
      if (autoUpdate) {
        autoSwitchOff()
      } else {
        autoSwitchOn();
        eventName = "auto_switch_on"
      }
      emit(eventName, ).catch(
        (e) => {console.log(e)}
      );
    };

    return (
      <div className="p-6 max-w-4xl mx-auto bg-gray-100 min-h-screen">
      {/* スイッチボタン */}
      <div className="flex justify-between items-center bg-white shadow-md rounded-lg p-4">
        <button
          onClick={handleClick}
          className={`px-4 py-2 font-semibold rounded transition ${
            autoUpdate ? "bg-green-500 text-white hover:bg-green-600" : "bg-gray-300 text-gray-700 hover:bg-gray-400"
          }`}
        >
          Auto Switch
        </button>
        <span className="text-lg font-semibold">{autoUpdate ? "ON" : "OFF"}</span>
      </div>

      {/* ゲームタイマー */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4 mt-4">
        <div className="bg-white shadow-md rounded-lg p-4 text-center">
          <p className="text-gray-500 text-sm">Game Time</p>
          <p className="text-xl font-bold">{formatTime(gametime)}</p>
        </div>

        <div className="bg-white shadow-md rounded-lg p-4 text-center">
          <p className="text-gray-500 text-sm">Next Drake Status</p>
          <p className="text-xl font-bold">{formatTime(drakeTime)}</p>
        </div>

        <div className="bg-white shadow-md rounded-lg p-4 text-center">
          <p className="text-gray-500 text-sm">Next Baron Status</p>
          <p className="text-xl font-bold">{baronName} / {formatTime(baronTime)}</p>
        </div>
      </div>

      {/* イベントログテーブル */}
      <div className="bg-white shadow-md rounded-lg p-4 mt-6">
        <h2 className="text-lg font-bold mb-2">Event Log</h2>
        <div className="max-h-64 overflow-y-auto">
          <table className="w-full border-collapse border border-gray-300">
            <thead className="bg-gray-200 text-gray-600 sticky top-0 z-10">
              <tr>
                <th className="border border-gray-300 px-4 py-2 text-left">ID</th>
                <th className="border border-gray-300 px-4 py-2 text-left">イベント名</th>
                <th className="border border-gray-300 px-4 py-2 text-left">発生時間</th>
              </tr>
            </thead>
            <tbody>
              {rows?.map((e, index) => (
                <tr key={e.eventID} className={index % 2 === 0 ? "bg-gray-50" : "bg-white"}>
                  <td className="border border-gray-300 px-4 py-2">{e.eventID}</td>
                  <td className="border border-gray-300 px-4 py-2">{e.eventName}</td>
                  <td className="border border-gray-300 px-4 py-2">{e.eventTime}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
    );
};

export default GameStatus;