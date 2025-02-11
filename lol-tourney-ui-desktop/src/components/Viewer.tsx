import React, { useEffect } from 'react'
import { useGameStatus } from "../hooks/useGameStatus";
import { listen } from "@tauri-apps/api/event";

const Viewer: React.FC = () => {
    const {
      autoUpdate,
      autoSwitchOn,
      autoSwitchOff,
      formatTime,
      gametime,
      drakeTime,
      baronName,
      baronTime,
     } = useGameStatus();

    useEffect(() => {
      const unlistenOn = listen("auto_switch_on", () => {
        autoSwitchOn()
      });
      const unlistenOff = listen("auto_switch_off", () => {
        autoSwitchOff()
      });
      return () => {
        unlistenOn.then((f) => f());
        unlistenOff.then((f) => f());
      };
    }, []);

    return (
      <div className="p-6 max-w-4xl mx-auto bg-gray-100 min-h-screen">
        {/* ゲームタイマー */}
        <div className="absolute top-0 left-0 w-full h-full pointer-events-none">
          {/* 中央にゲームタイマーを配置 */}
          <div className="absolute top-10 left-1/2 transform -translate-x-1/2 bg-black bg-opacity-50 px-6 py-2 rounded-lg">
            <p className="text-4xl font-bold text-white drop-shadow-lg">
              Game /{formatTime(gametime)}
            </p>
          </div>

          {/* 左下にドラゴンタイマー */}
          <div className="fixed bottom-10 left-10 bg-black bg-opacity-50 px-4 py-2 rounded-lg">
            <p className="text-lg text-white">Drake / {formatTime(drakeTime)}</p>
          </div>

          {/* 右下にバロンタイマー */}
          <div className="fixed bottom-10 right-10 bg-black bg-opacity-50 px-4 py-2 rounded-lg">
            <p className="text-lg text-white">{baronName} / {formatTime(baronTime)}</p>
          </div>
        </div>
      </div>
    );
};

export default Viewer;