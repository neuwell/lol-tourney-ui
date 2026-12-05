import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from '@tailwindcss/vite';

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;
// @ts-expect-error process is a nodejs global
const viewerPort = process.env.VIEWER_PORT ?? "3939";


// https://vitejs.dev/config/
export default defineConfig(async () => ({
  plugins: [
    react(),
    tailwindcss(),
  ],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    // 127.0.0.1 rather than "localhost": Node may bind "localhost" to IPv6 ::1
    // only, which port forwarding (e.g. VS Code from the devcontainer) can't reach.
    host: host || "127.0.0.1",
    hmr: host
      ? {
        protocol: "ws",
        host,
        port: 1421,
      }
      : undefined,
    // The viewer page (OBS browser source) talks to the app's local server.
    // In dev it is loaded from Vite, so forward its API/WebSocket requests.
    proxy: {
      "/api": `http://127.0.0.1:${viewerPort}`,
      "/ws": { target: `ws://127.0.0.1:${viewerPort}`, ws: true },
      "/ddragon": `http://127.0.0.1:${viewerPort}`,
      "/replays": `http://127.0.0.1:${viewerPort}`,
    },
    watch: {
      // 3. tell vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    rollupOptions: {
      input: {
        main: 'index.html',
        viewer: 'viewer.html',
        draft: 'draft.html',
        'draft-aram': 'draft-aram.html',
        replay: 'replay.html',
        result: 'result.html',
      }
    }
  }
}));
