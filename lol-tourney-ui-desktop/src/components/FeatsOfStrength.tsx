import React, { useEffect } from 'react'
import { useFeatsOfStrength } from "../hooks/useFeatsOfStrength";
import { listen } from "@tauri-apps/api/event";

const FeatsOfStrength: React.FC = () => {
  const {
    BlueProgressFoSKill,
    BlueProgressFoSTower,
    BlueProgressFoSObject,
    RedProgressFoSKill,
    RedProgressFoSTower,
    RedProgressFoSObject,
  } = useFeatsOfStrength();

  return (
    <div className="relative h-14">
      <div className="absolute top-0 h-6 w-92 left-1/2 transform -translate-x-1/2 bg-black/50 px-4 py-1 flex justify-center items-center">
        <div className="w-1/4 h-full px-2 py-1 flex items-center justify-end">
          <p className='text-xs text-white'>
            <img src="DragonChemtech.png" alt="Baron" className="w-6 h-6" />
          </p>
        </div>
        <div className="w-1/4 h-full px-2 py-1 flex items-center space-x-2 justify-end">
          <p className='text-xs text-white'>{BlueProgressFoSObject > 0 ? "■" : "□"}</p>
          <p className='text-xs text-white'>{BlueProgressFoSTower > 0 ? "▲" : "△"}</p>
          <p className='text-xs text-white'>{BlueProgressFoSKill >= 3 ? "●" : "○"}</p>
        </div>
        <div className="w-1/4 h-full px-2 py-1 flex items-center space-x-2">
          <p className='text-xs text-white'>{RedProgressFoSKill >= 3 ? "●" : "○"}</p>
          <p className='text-xs text-white'>{RedProgressFoSTower > 0 ? "▲" : "△"}</p>
          <p className='text-xs text-white'>{RedProgressFoSObject > 0 ? "■" : "□"}</p>
        </div>
        <div className="w-1/4 h-full px-2 py-1 flex items-center">
          <p className='text-xs text-white'>
            <img src="DragonHextech.png" alt="Baron" className="w-6 h-6" />
          </p>
          <p className='text-xs text-white'>
            <img src="DragonInfernal.png" alt="Baron" className="w-6 h-6" />
          </p>
        </div>
      </div>
    </div>
  );
};

export default FeatsOfStrength;