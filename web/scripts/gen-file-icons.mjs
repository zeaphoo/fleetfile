/**
 * Generate FleetFile's icon assets from two MIT-licensed VS Code icon themes:
 *
 *   - Great Icons   https://github.com/EmmanuelBeziat/vscode-great-icons
 *   - vscode-icons  https://github.com/vscode-icons/vscode-icons
 *
 * Great Icons is the primary source: its artwork is flatter and its folder
 * badges sit inside the folder outline. vscode-icons fills in everything Great
 * Icons lacks a vector for (it still ships ~50 icons as 24px PNGs) and the
 * extensions Great Icons does not map at all.
 *
 * The most common PNG-only types (image, video, audio, shell, toml, exe, lock,
 * the generic file) are redrawn as SVG in `web/assets/file-icons` so they match
 * Great Icons' style — see REDRAWN below.
 *
 *   git clone --depth 1 --filter=blob:none --sparse \
 *     https://github.com/EmmanuelBeziat/vscode-great-icons .cache/vscode-great-icons
 *   git clone --depth 1 --filter=blob:none --sparse \
 *     https://github.com/vscode-icons/vscode-icons .cache/vscode-icons
 *   pnpm gen:icons
 *
 * `PLAIN_FOLDERS=1 pnpm gen:icons` drops the per-folder-name badges (.git, src,
 * node_modules …) and gives every directory the same folder shape.
 *
 * Outputs are committed, so a normal `pnpm build` needs neither source:
 *   public/file-icons/{great,vsc,own}-*
 *   src/lib/file-icons.manifest.json
 */
import { existsSync } from "node:fs";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const webRoot = path.resolve(here, "..");

const greatDir = path.resolve(webRoot, process.env.GREAT_ICONS_DIR || ".cache/vscode-great-icons");
const vscodeDir = path.resolve(webRoot, process.env.VSCODE_ICONS_DIR || ".cache/vscode-icons");
const ownDir = path.join(webRoot, "assets", "file-icons");
const plainFolders = process.env.PLAIN_FOLDERS === "1";

const requireDir = (dir, hint) => {
  if (!existsSync(dir)) {
    console.error(`missing icon source: ${dir}\n  ${hint}`);
    process.exit(1);
  }
};
requireDir(greatDir, "git clone --depth 1 https://github.com/EmmanuelBeziat/vscode-great-icons .cache/vscode-great-icons");
requireDir(vscodeDir, "git clone --depth 1 https://github.com/vscode-icons/vscode-icons .cache/vscode-icons");

/**
 * Great Icons ships these as 24px PNGs; our redrawn SVGs replace them.
 * Everything else that is PNG is looked up in vscode-icons first.
 */
const REDRAWN = {
  "file.png": "file.svg",
  "image.png": "image.svg",
  "video.png": "video.svg",
  "audio.png": "audio.svg",
  "shell.png": "shell.svg",
  "toml.png": "toml.svg",
  "exe.png": "exe.svg",
};

/** vscode-icons names that differ from the Great Icons PNG they stand in for. */
const VSCODE_ALIASES = {
  "c-h.png": "cheader",
  "certificate.png": "cert",
  "cfm.png": "cfc",
  "coldfusion.png": "cfc",
  "cpp-h.png": "cppheader",
  "cursor.png": "cursorrules",
  "dust.png": "dustjs",
  "fish.png": "shell",
  "icon.png": "favicon",
  "markojs.png": "marko",
  "markup.png": "html",
  "rlang.png": "r",
};

const readJson = async (file) => JSON.parse(await fs.readFile(file, "utf8"));
const great = await readJson(path.join(greatDir, "icons.json"));

// ── vscode-icons mapping ───────────────────────────────────────────────────
/**
 * vscode-icons keeps its associations in TypeScript: `supportedExtensions.ts`
 * points at icons and, for most languages, at an entry of `languages.ts` which
 * carries the actual `knownExtensions`. Both files are parsed here so no
 * generated manifest has to be vendored.
 */
const vscManifestDir = path.join(vscodeDir, "src", "iconsManifest");
const grabQuoted = (text, field) => {
  const arr = text.match(new RegExp(`${field}:\\s*\\[([\\s\\S]*?)\\]`));
  return arr ? [...arr[1].matchAll(/["']([^"']+)["']/g)].map((m) => m[1]) : [];
};

const vscLanguages = {};
{
  const lines = (await fs.readFile(path.join(vscManifestDir, "languages.ts"), "utf8")).split("\n");
  let current = null;
  for (const line of lines) {
    const start = line.match(/^ {2}(\w+):\s*\{(.*)$/);
    if (start) {
      current = { text: start[2] };
      vscLanguages[start[1]] = current;
      continue;
    }
    if (!current) continue;
    if (/^ {2}\},?$/.test(line)) {
      current = null;
      continue;
    }
    current.text += `\n${line}`;
  }
  for (const [key, lang] of Object.entries(vscLanguages)) {
    vscLanguages[key] = {
      extensions: grabQuoted(lang.text, "knownExtensions"),
      filenames: grabQuoted(lang.text, "knownFilenames"),
    };
  }
}

const vscExtensions = {};
const vscFilenames = {};
{
  const src = await fs.readFile(path.join(vscManifestDir, "supportedExtensions.ts"), "utf8");
  const set = (map, key, icon) => {
    const k = key.toLowerCase();
    if (k && !(k in map)) map[k] = icon;
  };
  let depth = 0;
  let start = -1;
  for (let i = src.indexOf("[", src.indexOf("supported:")); i < src.length; i++) {
    if (src[i] === "{") {
      if (++depth === 1) start = i;
    } else if (src[i] === "}") {
      if (depth === 1 && start >= 0) {
        const entry = src.slice(start, i + 1);
        const icon = (entry.match(/icon:\s*["']([^"']+)["']/) || [])[1];
        if (icon) {
          for (const ext of grabQuoted(entry, "extensions")) set(vscExtensions, ext, icon);
          for (const name of grabQuoted(entry, "filenames")) set(vscFilenames, name, icon);
          const langList = (entry.match(/languages:\s*\[([\s\S]*?)\]/) || [])[1] || "";
          for (const [, langName] of langList.matchAll(/languages\.(\w+)/g)) {
            const lang = vscLanguages[langName];
            if (!lang) continue;
            for (const ext of lang.extensions) set(vscExtensions, ext, icon);
            for (const name of lang.filenames) set(vscFilenames, name, icon);
          }
        }
        start = -1;
      }
      depth--;
    }
  }
}

/** Resolve a vscode-icons file for an icon name or an extension key. */
const vscEntry = (iconName) => {
  for (const candidate of [`file_type_${iconName}.svg`, `${iconName}.svg`]) {
    const file = path.join(vscodeDir, "icons", candidate);
    if (existsSync(file)) return { id: `vsc-${candidate}`, file };
  }
  return null;
};
const vscByKey = (key) => vscEntry(vscFilenames[key] || vscExtensions[key] || "");
const vscByIcon = (pngName) => vscEntry(VSCODE_ALIASES[pngName] || pngName.replace(/\.png$/, ""));

// ── sources ────────────────────────────────────────────────────────────────
/** id → absolute file. Ids keep the extension (`great-rust.svg`, `own-file.svg`). */
const sources = new Map();
for (const name of await fs.readdir(ownDir)) sources.set(`own-${name}`, path.join(ownDir, name));

const add = (entry) => {
  if (!entry) return null;
  if (!sources.has(entry.id)) sources.set(entry.id, entry.file);
  return entry.id;
};

const greatEntry = (definitionId, key) => {
  const iconPath = great.iconDefinitions[definitionId]?.iconPath;
  // A few Great Icons entries point at definitions that no longer exist.
  if (!iconPath) return null;
  const file = path.posix.join(greatDir, "icons", iconPath.replace(/^\.\/icons\//, ""));
  const name = path.basename(file);
  if (REDRAWN[name]) return { id: `own-${REDRAWN[name]}`, file: path.join(ownDir, REDRAWN[name]) };
  if (name.endsWith(".svg")) return { id: `great-${name}`, file };
  // Great Icons only has a 24px PNG: ask vscode-icons for a vector version of
  // the same type, by extension key first and by icon name second.
  return vscByKey(key) || vscByIcon(name) || { id: `great-${name}`, file };
};

/** Collapse `.git`, `__tests__`, `-src` to `git`, `tests`, `src`. */
const normalizeFolder = (name) => name.toLowerCase().replace(/^[._\s-]+|[._\s-]+$/g, "");

// ── tables ─────────────────────────────────────────────────────────────────
const greatFolderFile = (definitionId) =>
  path.posix.join(greatDir, "icons", great.iconDefinitions[definitionId].iconPath.replace(/^\.\/icons\//, ""));

const manifest = {
  file: "own-file.svg",
  folder: add({ id: "great-folder.svg", file: greatFolderFile(great.folder) }),
  folderOpen: add({ id: "great-folder-open.svg", file: greatFolderFile(great.folderExpanded) }),
  fileNames: {},
  fileExtensions: {},
  folderNames: {},
  folderNamesOpen: {},
};

const copyMap = (sourceMap, targetMap, resolve, { normalize = (k) => k.toLowerCase() } = {}) => {
  for (const [key, definitionId] of Object.entries(sourceMap || {})) {
    const k = normalize(key);
    if (!k || k in targetMap) continue;
    const id = add(resolve(definitionId, k));
    if (id) targetMap[k] = id;
  }
};

copyMap(great.fileNames, manifest.fileNames, greatEntry);
copyMap(great.fileExtensions, manifest.fileExtensions, greatEntry);
if (!plainFolders) {
  copyMap(great.folderNames, manifest.folderNames, greatEntry, { normalize: normalizeFolder });
  copyMap(great.folderNamesExpanded, manifest.folderNamesOpen, greatEntry, { normalize: normalizeFolder });
}

// Everything Great Icons does not map at all: take vscode-icons' association.
for (const [key, icon] of Object.entries(vscExtensions)) {
  if (key in manifest.fileExtensions) continue;
  const id = add(vscEntry(icon));
  if (id) manifest.fileExtensions[key] = id;
}
for (const [key, icon] of Object.entries(vscFilenames)) {
  if (key in manifest.fileNames) continue;
  const id = add(vscEntry(icon));
  if (id) manifest.fileNames[key] = id;
}

// Great Icons has no lock-file icon; use the redrawn padlock.
manifest.fileExtensions.lock = "own-lock.svg";

// ── write ──────────────────────────────────────────────────────────────────
const publicIcons = path.join(webRoot, "public", "file-icons");
await fs.rm(publicIcons, { recursive: true, force: true });
await fs.mkdir(publicIcons, { recursive: true });

let bytes = 0;
for (const [id, source] of sources) {
  const data = await fs.readFile(source);
  bytes += data.length;
  await fs.writeFile(path.join(publicIcons, id), data);
}

const license = async (title, url, file) =>
  [`### ${title}`, url, "", await fs.readFile(file, "utf8"), ""].join("\n");

await fs.writeFile(
  path.join(publicIcons, "LICENSE"),
  [
    "File and folder icons bundled with FleetFile.",
    "Trimmed subsets, generated by web/scripts/gen-file-icons.mjs — see that file for",
    "the exact sources. All icon sets are MIT licensed; their license texts follow.",
    "",
    "Files named own-* are original FleetFile artwork (MIT, same license as the project).",
    "",
    await license(
      "Great Icons",
      "https://github.com/EmmanuelBeziat/vscode-great-icons",
      path.join(greatDir, "LICENSE"),
    ),
    await license("vscode-icons", "https://github.com/vscode-icons/vscode-icons", path.join(vscodeDir, "LICENSE")),
  ].join("\n"),
);

await fs.writeFile(
  path.join(webRoot, "src", "lib", "file-icons.manifest.json"),
  `${JSON.stringify(manifest)}\n`,
);

const count = (obj) => Object.keys(obj).length;
console.log(
  [
    `icons: ${sources.size} (${(bytes / 1024).toFixed(0)} KiB)`,
    `file names: ${count(manifest.fileNames)}`,
    `extensions: ${count(manifest.fileExtensions)}`,
    `folders: ${count(manifest.folderNames)} / open: ${count(manifest.folderNamesOpen)}`,
  ].join(" · "),
);
