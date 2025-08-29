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

  const blueKills = 9
  const blueGold = 15.2
  const blueTowers = 2
  const blueBarons = 2
  const blueGrubs = 4
  const blueTeamName = "Knights"

  const redKills = 10
  const redGold = 14.8
  const redTowers = 2
  const redBarons = 2
  const redGrubs = 2
  const redTeamName = "Fighters"

  return (
    <div className="relative h-14">
      <div className="absolute flex top-0 h-14 w-140 left-1/2 transform -translate-x-1/2 bg-gradient-to-r from-blue-600/80 via-black/80 to-red-600/80 px-4 py-2">
        {/* 青チーム情報 */}
        <div className="w-2/6 flex items-center space-x-2 text-white justify-center items-center">
          <div className="mr-8">
            <p className="text-m">{blueTeamName}</p>
          </div>
          <div className="flex flex-col items-center">
            <img src="Grub-icon.png" alt="V" className="w-4 h-4" />
            <p className="text-lg">{blueGrubs}</p>
          </div>
          <div className="flex flex-col items-center">
            <img src="Baron-icon.png" alt="B" className="w-4 h-4" />
            <p className="text-lg">{blueBarons}</p>
          </div>
          <div className="flex flex-col items-center">
            <img src="Tower-icon.png" alt="T" className="w-4 h-4" />
            <p className="text-lg">{blueTowers}</p>
          </div>
          <div className="flex flex-col items-center">
            <img src="Gold-icon.png" alt="G" className="w-4 h-4" />
            <p className="text-lg">{blueGold.toFixed(1)}k</p>
          </div>
        </div>

        {/* ゲームタイマー */}
        <div className="w-2/6 flex justify-center items-center">
          <div className="w-10 flex flex-col items-center">
            <img src="Kills-icon.png" alt="D" className="w-2 h-2" />
            <p className="text-3xl text-white font-bold">{blueKills}</p>
          </div>
          <div className="w-6 flex flex-col justify-center items-center px-8" >
            <p className="text-2xl text-white">★</p>
            <p className="text-l text-white">{formatTime(gametime)}</p>
          </div>
          <div className="w-10 flex flex-col items-center">
            <img src="Kills-icon.png" alt="D" className="w-2 h-2" />
            <p className="text-3xl text-white font-bold">{redKills}</p>
          </div>
        </div>

        {/* 赤チーム情報 */}
        <div className="w-2/6 flex items-center space-x-2 text-white justify-center items-center">
          <div className="flex flex-col items-center">
            <img src="Gold-icon.png" alt="G" className="w-4 h-4" />
            <p className="text-lg">{redGold.toFixed(1)}k</p>
          </div>
          <div className="flex flex-col items-center">
            <img src="Tower-icon.png" alt="T" className="w-4 h-4" />
            <p className="text-lg">{redTowers}</p>
          </div>
          <div className="flex flex-col items-center">
            <img src="Baron-icon.png" alt="B" className="w-4 h-4" />
            <p className="text-lg">{redBarons}</p>
          </div>
          <div className="flex flex-col items-center">
            <img src="Grub-icon.png" alt="V" className="w-4 h-4" />
            <p className="text-lg">{redGrubs}</p>
          </div>
          <div className="ml-8">
            <p className="text-m">{redTeamName}</p>
          </div>
        </div>
      </div>

      {/* バロンのリスポーンタイマー */}
      <div className="fixed top left-0 w-30 h-12 bg-black/80 flex">
        <img src={baronName + ".jpg"} alt="Baron" className="w-12 h-12 mr-2" />
        <div className="flex flex-col items-center">
          <p className="text-2xl font-bold text-white">{formatTime(baronTime, true)}</p>
          <p className="text-xs text-gray-400 tracking-wide">{baronName} </p>
        </div>
      </div>

      {/* ドラゴンのリスポーンタイマー */}
      <div className="fixed top right-0 w-30 h-12 bg-black/80 flex justify-end">
        <div className="flex flex-col items-center">
          <p className="text-2xl font-bold text-white">{formatTime(drakeTime, true)}</p>
          <p className="text-xs text-gray-400 tracking-wide">Drake</p>
        </div>
        <img src="ElderDragon.jpg" alt="Drake" className="w-12 h-12 ml-2" />
      </div>
    </div>
  );
};

export default Viewer;