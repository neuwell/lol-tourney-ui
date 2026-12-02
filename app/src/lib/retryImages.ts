const RETRY_DELAYS_MS = [1000, 3000, 10_000, 30_000, 60_000];

/**
 * Loads images from the app's server (`/ddragon/`) again when they fail, on
 * the whole page: an <img> never does by itself, so one failure (the app
 * restarting, the network down) would show until the page is reloaded.
 * Meanwhile the image is hidden, rather than shown as broken.
 */
export const retryImages = () => {
  const failures = new WeakMap<HTMLImageElement, { src: string; count: number }>();
  const ours = (target: EventTarget | null): target is HTMLImageElement =>
    target instanceof HTMLImageElement && new URL(target.src, location.href).pathname.startsWith("/ddragon/");

  // Neither event bubbles: caught on the way down.
  document.addEventListener(
    "error",
    (e) => {
      const img = e.target;
      if (!ours(img)) return;
      img.style.visibility = "hidden";
      const src = img.src;
      const last = failures.get(img);
      const count = last?.src === src ? last.count : 0;
      failures.set(img, { src, count: count + 1 });
      if (count >= RETRY_DELAYS_MS.length) return;
      setTimeout(() => {
        // Gone, or showing something else by now (another champion, the default skin).
        if (img.isConnected && img.src === src) img.src = src;
      }, RETRY_DELAYS_MS[count]);
    },
    true,
  );
  document.addEventListener(
    "load",
    (e) => {
      if (!ours(e.target)) return;
      failures.delete(e.target);
      e.target.style.visibility = "";
    },
    true,
  );
};
