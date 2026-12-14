import { useState } from "react";
import { FileIcon } from "@/components/FileIcon";
import { api } from "@/lib/api";

const isSvg = (name) => /\.svg$/i.test(name || "");

/**
 * Preview tile for image entries, with a graceful fallback.
 *
 * The server renders thumbnails with the `image` crate, which cannot decode SVG
 * (and fails on corrupt / oversized files too). Requests for those would leave
 * the browser's broken-image placeholder in the grid, so SVGs are served raw
 * from /api/asset (browsers render them natively) and anything that still fails
 * degrades to the file-type icon.
 *
 * @param entry         directory entry (needs `name` and `path`)
 * @param src           thumbnail URL (ignored for SVG)
 * @param imgClassName  classes for the <img> (size + rounded/object-cover)
 * @param iconClassName classes for the fallback icon
 * @param color         folder colour tag, forwarded to the fallback icon
 */
export function FileThumbnail({ entry, src, imgClassName, iconClassName, color = null }) {
  const [failed, setFailed] = useState(false);

  if (failed) {
    return <FileIcon entry={entry} className={iconClassName} color={color} />;
  }

  return (
    <img
      src={isSvg(entry.name) ? api.assetUrl(entry.path) : src}
      alt=""
      aria-hidden="true"
      loading="lazy"
      decoding="async"
      draggable={false}
      onError={() => setFailed(true)}
      className={imgClassName}
    />
  );
}
