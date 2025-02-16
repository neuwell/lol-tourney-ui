import React, { useEffect } from 'react'
import { useGameStatus } from "../hooks/useGameStatus";
import { listen } from "@tauri-apps/api/event";

const Viewer: React.FC = () => {
  const {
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
    <div className="p-6 max-w-4xl mx-auto min-h-screen">
      {/* ゲームタイマー */}
      <div className="absolute top-0 left-0 w-full h-full pointer-events-none">
        {/* 中央にゲームタイマーを配置 */}
        <div className="absolute top left-1/2 transform -translate-x-1/2 bg-black bg-opacity-50 px-6 py-2">
          <p className="text-2xl font-bold text-white drop-shadow-lg">
            {formatTime(gametime)}
          </p>
        </div>

        <div
          className="fixed top left-0 px-4 py-2 text-white text-lg bg-black bg-opacity-50 bg-[url(/Grub.jpg)]"
        // style={{
        //   backgroundImage: `url(/${baronName}.jpg)`,
        //   backgroundSize: "cover",
        //   backgroundPosition: "center",
        //   backgroundBlendMode: "overlay",
        // }}
        >
          <p className="backdrop-blur-sm">{baronName} / {formatTime(baronTime)}</p>
        </div>

        <div className="fixed top right-0 bg-black bg-opacity-50 px-4 py-2">
          <p className="text-lg text-white">Drake / {formatTime(drakeTime)}</p>
        </div>
      </div>

      {/* <div>
        <img src="/Grub.jpg" className="logo vite" alt="Vite logo" />
      </div> */}
    </div>
  );
};

export default Viewer;