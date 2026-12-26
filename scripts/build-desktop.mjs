import { copyFileSync, existsSync, readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { homedir } from "node:os";
import { delimiter, join } from "node:path";

process.env.PATH += delimiter + join(homedir(), ".cargo", "bin");
function run(program, args) {
  execFileSync(program, args, { stdio: "inherit" });
}
const tauri = (...args) => run(process.execPath, ["node_modules/@tauri-apps/cli/tauri.js", ...args]);
if (["sing-box.exe", "geoip-ru.srs", "geosite-category-ru.srs", "sing-box.LICENSE"].some(
  file => !existsSync(join("src-tauri/binaries", file))
)) {
  run("powershell.exe", ["-NoProfile", "-File", "src-tauri/binaries/download-sing-box.ps1"]);
}
tauri("icon", "public/restvpn.svg", "-o", "target/app-icons");
for (const name of ["icon.ico", "icon.png"]) {
  copyFileSync(join("target/app-icons", name), join("src-tauri/icons", name));
}
tauri("build", "--no-bundle");
const exe = readFileSync("target/release/RestVPN.exe");
const assets = readFileSync("dist/index.html", "utf8").match(/index-[\w-]+\.(?:js|css)/g);
if (!assets || assets.length < 2 || assets.some(name => !exe.includes(name))) {
  throw new Error("RestVPN.exe does not contain the latest frontend assets");
}
console.log("Verified embedded UI:", assets.join(", "));
// Each image in the ICO is embedded in the EXE as a separate RT_ICON.
// Fail if Cargo reused an older resource object during an incremental build.
const icon = readFileSync("src-tauri/icons/icon.ico");
const frames = icon.readUInt16LE(4);
if (!frames) throw new Error("Empty application icon");
for (let i = 0; i < frames; i++) {
  const entry = 6 + i * 16;
  const length = icon.readUInt32LE(entry + 8);
  const offset = icon.readUInt32LE(entry + 12);
  if (!exe.includes(icon.subarray(offset, offset + length))) {
    throw new Error("The Windows EXE contains a stale application icon");
  }
}
console.log("Verified Windows icon:", frames, "sizes");
