// Downloads the ffmpeg that the Windows build ships next to the app (the
// replay recorder, src-tauri/src/replay/recorder.rs) into
// src-tauri/binaries/, named as Tauri's externalBin expects
// (tauri.windows.conf.json). Runs before `tauri dev` / `tauri build` on
// Windows; does nothing when the file is already there.
//
// The build is Gyan's "essentials" ffmpeg 9.1 (GPL; with libx264, NVENC,
// Quick Sync, AMF, gdigrab, ddagrab and gfxcapture (Windows Graphics
// Capture, since 8.0)), checked against its SHA-256.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, copyFileSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const VERSION = "9.1";
const URL = `https://github.com/GyanD/codexffmpeg/releases/download/${VERSION}/ffmpeg-${VERSION}-essentials_build.zip`;
const SHA256 = "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd";
const TRIPLE = "x86_64-pc-windows-msvc";

const binaries = join(dirname(fileURLToPath(import.meta.url)), "..", "src-tauri", "binaries");
const target = join(binaries, `ffmpeg-${TRIPLE}.exe`);
// The license ships with the installer too (tauri.windows.conf.json, THIRD-PARTY-NOTICES.md).
const license = join(binaries, "FFMPEG-LICENSE.txt");
if (existsSync(target) && existsSync(license)) process.exit(0);

console.log(`fetching ffmpeg ${VERSION} for the replay recorder…`);
const res = await fetch(URL);
if (!res.ok) throw new Error(`${URL}: ${res.status}`);
const zip = Buffer.from(await res.arrayBuffer());
const sha = createHash("sha256").update(zip).digest("hex");
if (sha !== SHA256) throw new Error(`ffmpeg zip checksum mismatch: ${sha}`);

const work = mkdtempSync(join(tmpdir(), "ffmpeg-"));
try {
  const zipPath = join(work, "ffmpeg.zip");
  writeFileSync(zipPath, zip);
  const inner = `ffmpeg-${VERSION}-essentials_build`;
  // Windows 10+ has bsdtar, which reads zip; elsewhere unzip.
  if (process.platform === "win32") execFileSync("tar", ["-xf", zipPath, "-C", work], { stdio: "inherit" });
  else execFileSync("unzip", ["-q", zipPath, `${inner}/bin/ffmpeg.exe`, `${inner}/LICENSE`, "-d", work], { stdio: "inherit" });
  mkdirSync(binaries, { recursive: true });
  copyFileSync(join(work, inner, "bin", "ffmpeg.exe"), target);
  writeFileSync(license, readFileSync(join(work, inner, "LICENSE")));
  console.log(`ffmpeg: ${target}`);
} finally {
  rmSync(work, { recursive: true, force: true });
}
