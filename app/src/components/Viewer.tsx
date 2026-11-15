import React from 'react'
import type { ViewState } from "../bindings/ViewState";
import { formatTime } from "../lib/time";

const Viewer: React.FC<{ state?: ViewState }> = ({ state }) => {
  const game = state?.game;
  const gametime = game?.game_time ?? 0;
  const drakeTime = (game?.next_drake.respawn_time ?? 300) - gametime;
  // Known once the rift transforms (after the 2nd dragon); icons are public/Dragon<Element>.png.
  const soul = game?.next_drake.soul ?? null;
  const baronName = game?.next_baron.name ?? "Grub";
  const baronTime = (game?.next_baron.respawn_time ?? 330) - gametime;

  const blue = game?.scoreboard.blue;
  const red = game?.scoreboard.red;

  // gold / grubs / barons are null until the spectator-screen OCR provides them;
  // show placeholders meanwhile.
  const blueGold = (blue?.gold ?? 15200) / 1000
  const blueGrubs = blue?.grubs ?? 4
  const blueBarons = blue?.barons ?? 2
  const redGold = (red?.gold ?? 14800) / 1000
  const redGrubs = red?.grubs ?? 2
  const redBarons = red?.barons ?? 2

  const blueKills = blue?.kills ?? 0
  const blueTowers = blue?.towers ?? 0
  const blueTeamName = state?.teams.blue ?? "Blue"

  const redKills = red?.kills ?? 0
  const redTowers = red?.towers ?? 0
  const redTeamName = state?.teams.red ?? "Red"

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
          <p className="text-xs text-gray-400 tracking-wide">{soul ?? "Drake"}</p>
        </div>
        <img
          src={soul ? `Dragon${soul}.png` : "ElderDragon.jpg"}
          alt={soul ?? "Drake"}
          className="w-12 h-12 ml-2"
          onError={(e) => { e.currentTarget.src = "ElderDragon.jpg"; }}
        />
      </div>
    </div>
  );
};

export default Viewer;
