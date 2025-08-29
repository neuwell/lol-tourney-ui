import { invoke } from "@tauri-apps/api/core";
import { useRef, useState } from "react";

export const useFeatsOfStrength = () => {
  const BlueProgressFoSKill = 3
  const BlueProgressFoSTower = 0
  const BlueProgressFoSObject = 0
  const RedProgressFoSKill = 0
  const RedProgressFoSTower = 1
  const RedProgressFoSObject = 0
  return {
    BlueProgressFoSKill,
    BlueProgressFoSTower,
    BlueProgressFoSObject,
    RedProgressFoSKill,
    RedProgressFoSTower,
    RedProgressFoSObject,
  }
}