#!/usr/bin/env node
// Copies the fleetfile server binary into xapp/bin so electron-builder can
// bundle it as an extra resource. Keeping the copy (instead of pointing
// `extraResources` straight at target/release) makes the Windows `.exe`
// suffix and the executable bit explicit on every platform.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..", "..");
const ext = process.platform === "win32" ? ".exe" : "";
const profile = process.env.FLEETFILE_PROFILE || "release";

const source = path.join(root, "target", profile, `fleetfile${ext}`);
const outDir = path.join(root, "xapp", "bin");
const target = path.join(outDir, `fleetfile${ext}`);

if (!fs.existsSync(source)) {
  console.error(`缺少服务端二进制：${source}`);
  console.error(
    profile === "release"
      ? "先运行：cargo build -p fleetfile --release"
      : `先运行：cargo build -p fleetfile --profile ${profile}`,
  );
  process.exit(1);
}

fs.mkdirSync(outDir, { recursive: true });
fs.copyFileSync(source, target);
if (process.platform !== "win32") fs.chmodSync(target, 0o755);
console.log(`已复制 ${source} -> ${target}`);
