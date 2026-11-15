/** Format seconds as m:ss. With `live`, zero or negative remaining time shows "LIVE". */
export const formatTime = (seconds: number, live: boolean = false): string => {
  const whole = Math.floor(seconds);
  if (live && whole <= 0) {
    return "LIVE";
  }
  const minutes = Math.floor(whole / 60);
  const remainingSeconds = whole % 60;
  return `${minutes}:${remainingSeconds.toString().padStart(2, "0")}`;
};
