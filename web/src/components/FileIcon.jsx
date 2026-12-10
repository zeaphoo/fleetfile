import { useState } from "react";
import { entryIcon, fileIconUrl, defaultFile, defaultFolder } from "@/lib/file-icons";
import { useSettingsStore, folderIconHex } from "@/store/settings-store";

/** CSS mask so a single-colour silhouette can be tinted with any colour. */
export const iconMaskStyle = (url) => {
  const value = `url("${url}")`;
  return {
    maskImage: value,
    WebkitMaskImage: value,
    maskSize: "contain",
    WebkitMaskSize: "contain",
    maskPosition: "center",
    WebkitMaskPosition: "center",
    maskRepeat: "no-repeat",
    WebkitMaskRepeat: "no-repeat",
  };
};

/**
 * File/folder icon, drawn in the icon theme's own colours (Great Icons, with
 * vscode-icons and our own redrawn SVGs filling the gaps — all MIT).
 *
 * Directories the theme has no badge for are drawn as a flat silhouette tinted
 * with the user's `folderIconColor` setting; labelled folders (`.git`, `src`,
 * `node_modules` …) keep the artwork's colours.
 *
 * @param entry     directory entry (`{ name, is_dir, file_type }`)
 * @param className size classes; the icon keeps its aspect ratio
 * @param color     folder colour tag, shown as a dot so the artwork stays intact
 * @param expanded  draw the open-folder variant (tree view)
 */
export function FileIcon({ entry, className = "h-4 w-4", color = null, expanded = false }) {
  const icon = entryIcon(entry, { expanded });
  const folderIconColor = useSettingsStore((s) => s.folderIconColor);
  const [broken, setBroken] = useState(false);

  if (entry?.is_dir && !color && icon === defaultFolder(expanded)) {
    return (
      <span
        aria-hidden="true"
        className={`inline-block shrink-0 ${className}`}
        style={{ ...iconMaskStyle(fileIconUrl(icon)), backgroundColor: folderIconHex(folderIconColor) }}
      />
    );
  }

  // A missing asset (stale build, partial deploy) would otherwise leave the
  // browser's broken-image glyph in the grid; degrade to the generic file shape.
  if (broken) {
    return (
      <span
        aria-hidden="true"
        className={`inline-block shrink-0 bg-muted-foreground/40 ${className}`}
        style={iconMaskStyle(fileIconUrl(defaultFile))}
      />
    );
  }

  return (
    <span className={`relative inline-block shrink-0 ${className}`}>
      <img
        src={fileIconUrl(icon)}
        onError={() => setBroken(true)}
        alt=""
        aria-hidden="true"
        draggable={false}
        decoding="async"
        className="h-full w-full object-contain"
      />
      {color ? (
        <span
          className="absolute -right-1 -top-1 aspect-square w-1/5 rounded-full ring-1 ring-background"
          style={{ backgroundColor: color }}
        />
      ) : null}
    </span>
  );
}
