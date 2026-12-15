import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import { useFileStore } from "@/store/file-store";
import { useSettingsStore } from "@/store/settings-store";
import { useFileActions } from "@/hooks/use-file-actions";
import { FileIcon } from "@/components/FileIcon";
import { FileThumbnail } from "@/components/FileThumbnail";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { formatDate, formatSize } from "@/lib/file-utils";
import { folderColorHex } from "@/lib/folder-colors";
import { filterEntries } from "@/lib/visible-entries";

const WIDTH_KEY = "fleetfile:rightPanelWidth";
const DEFAULT_WIDTH = 320;
const MIN_WIDTH = 240;
const MAX_WIDTH = 560;
const TEXT_PREVIEW_LIMIT = 512 * 1024;
const TEXT_TYPES = ["text", "code", "file"];

function clampWidth(width) {
  const max = Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, window.innerWidth - 420));
  return Math.min(max, Math.max(MIN_WIDTH, Math.round(width)));
}

function loadWidth() {
  try {
    const saved = Number(localStorage.getItem(WIDTH_KEY));
    if (Number.isFinite(saved) && saved > 0) return clampWidth(saved);
  } catch {
    /* noop */
  }
  return clampWidth(DEFAULT_WIDTH);
}

function InfoRow({ label, children }) {
  return (
    <div className="grid grid-cols-[64px_1fr] gap-2 py-1 text-xs">
      <span className="text-muted-foreground">{label}</span>
      <span className="break-all">{children}</span>
    </div>
  );
}

function FilePreview({ entry, color }) {
  const { t } = useTranslation();
  const [text, setText] = useState(null);
  const [state, setState] = useState("idle");

  const isImage = !entry.is_dir && entry.file_type === "image";
  const isVideo = !entry.is_dir && entry.file_type === "video";
  const isAudio = !entry.is_dir && entry.file_type === "audio";
  const isText = !entry.is_dir && TEXT_TYPES.includes(entry.file_type);

  useEffect(() => {
    setText(null);
    setState("idle");
    if (!isText) return;
    if ((entry.size || 0) > TEXT_PREVIEW_LIMIT) {
      setState("large");
      return;
    }
    let cancelled = false;
    setState("loading");
    api
      .readTextFile(entry.path)
      .then((r) => {
        if (cancelled) return;
        setText((r.content || "").slice(0, 4000));
        setState("ready");
      })
      .catch(() => {
        if (!cancelled) setState("error");
      });
    return () => {
      cancelled = true;
    };
  }, [entry.path, entry.size, isText]);

  if (isImage) {
    return (
      <div className="flex h-44 items-center justify-center rounded-md border bg-muted/30 p-3">
        <FileThumbnail
          entry={entry}
          src={api.thumbnailUrl(entry.path, 512, entry.modified)}
          imgClassName="max-h-full max-w-full rounded object-contain"
          iconClassName="h-16 w-16"
          color={color}
        />
      </div>
    );
  }

  if (isVideo) {
    return (
      <div className="flex h-44 items-center justify-center overflow-hidden rounded-md border bg-black/90">
        <video
          key={entry.path}
          src={api.assetUrl(entry.path)}
          controls
          className="max-h-full max-w-full"
        />
      </div>
    );
  }

  if (isAudio) {
    return (
      <div className="flex h-24 flex-col items-center justify-center gap-2 rounded-md border bg-muted/30 px-3">
        <FileIcon entry={entry} className="h-8 w-8" color={color} />
        <audio key={entry.path} src={api.assetUrl(entry.path)} controls className="w-full" />
      </div>
    );
  }

  if (isText) {
    return (
      <div className="rounded-md border bg-muted/30 p-3">
        {state === "loading" && (
          <p className="text-xs text-muted-foreground">{t("common.loading")}</p>
        )}
        {state === "large" && (
          <p className="text-xs text-muted-foreground">{t("rightpanel.textTooLarge")}</p>
        )}
        {state === "error" && (
          <p className="text-xs text-muted-foreground">{t("rightpanel.unsupported")}</p>
        )}
        {state === "ready" && text != null && (
          <pre className="max-h-40 overflow-auto whitespace-pre-wrap break-all font-mono text-[11px] leading-relaxed">
            {text}
          </pre>
        )}
      </div>
    );
  }

  return (
    <div className="flex h-40 items-center justify-center rounded-md border bg-muted/30">
      <FileIcon entry={entry} className="h-16 w-16" color={color} />
    </div>
  );
}

/**
 * Collapsible right-hand info & preview panel. Closed by default so it never
 * reserves a blank column; its width is adjustable and persisted.
 */
export function RightPanel({ open, onClose }) {
  const { t } = useTranslation();
  const tab = useFileStore((s) => s.activeTab());
  const folderColors = useFileStore((s) => s.folderColors);
  const showHidden = useSettingsStore((s) => s.showHidden);
  const actions = useFileActions();
  const [width, setWidth] = useState(loadWidth);
  const widthRef = useRef(width);
  const dragRef = useRef(null);

  const persistWidth = (value) => {
    try {
      localStorage.setItem(WIDTH_KEY, String(value));
    } catch {
      /* noop */
    }
  };

  const updateWidth = (value) => {
    const next = clampWidth(value);
    widthRef.current = next;
    setWidth(next);
    return next;
  };

  const onPointerDown = (e) => {
    if (e.pointerType === "mouse" && e.button !== 0) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    dragRef.current = { startX: e.clientX, startWidth: widthRef.current };
    document.body.style.cursor = "col-resize";
  };

  const onPointerMove = (e) => {
    if (!dragRef.current) return;
    const delta = dragRef.current.startX - e.clientX;
    updateWidth(dragRef.current.startWidth + delta);
  };

  const finishDrag = (e) => {
    if (!dragRef.current) return;
    dragRef.current = null;
    document.body.style.cursor = "";
    persistWidth(widthRef.current);
    try {
      if (e.currentTarget.hasPointerCapture(e.pointerId)) {
        e.currentTarget.releasePointerCapture(e.pointerId);
      }
    } catch {
      /* noop */
    }
  };

  const onHandleKeyDown = (e) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    const step = e.shiftKey ? 48 : 16;
    const next = updateWidth(
      widthRef.current + (e.key === "ArrowLeft" ? step : -step),
    );
    persistWidth(next);
  };

  if (!open || !tab) return null;

  const selection = tab.selection || [];
  const entry = selection.length === 1 ? selection[0] : null;
  const color = entry?.is_dir ? folderColors?.[entry.path] || null : null;
  const visibleEntries = filterEntries(tab.entries || [], tab.filter, { showHidden });
  const totalSize = selection.reduce((sum, item) => sum + (item.size || 0), 0);

  return (
    <aside
      className="flex shrink-0 border-l bg-background"
      style={{ width }}
      aria-label={t("rightpanel.title")}
    >
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label={t("rightpanel.resize")}
        aria-valuenow={width}
        aria-valuemin={MIN_WIDTH}
        aria-valuemax={MAX_WIDTH}
        tabIndex={0}
        title={t("rightpanel.resize")}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={finishDrag}
        onPointerCancel={finishDrag}
        onLostPointerCapture={() => {
          if (dragRef.current) {
            dragRef.current = null;
            document.body.style.cursor = "";
            persistWidth(widthRef.current);
          }
        }}
        onKeyDown={onHandleKeyDown}
        className="w-1 shrink-0 cursor-col-resize touch-none bg-transparent outline-none transition-colors hover:bg-accent focus-visible:bg-accent"
      />

      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <div className="flex h-7 shrink-0 items-center justify-between border-b px-3">
          <span className="text-xs font-medium text-muted-foreground">
            {t("rightpanel.title")}
          </span>
          <button
            className="flex h-5 w-5 items-center justify-center rounded text-muted-foreground hover:bg-accent hover:text-foreground"
            title={t("rightpanel.close")}
            aria-label={t("rightpanel.close")}
            onClick={onClose}
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>

        {selection.length === 0 && (
          <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-2.5 p-4 text-center">
            <FileIcon
              entry={{ name: tab.cwd || "", is_dir: true, file_type: "directory" }}
              className="h-14 w-14"
            />
            <div className="min-w-0">
              <div className="text-sm font-medium">{t("rightpanel.folder")}</div>
              <div className="mt-1 break-all text-xs text-muted-foreground">
                {tab.cwd || "—"}
              </div>
            </div>
            <div className="text-xs text-muted-foreground">
              {t("rightpanel.items", { count: visibleEntries.length })}
            </div>
            <p className="text-xs text-muted-foreground">{t("rightpanel.selectHint")}</p>
          </div>
        )}

        {selection.length > 1 && (
          <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-2.5 p-4 text-center">
            <div className="text-sm font-medium">
              {t("rightpanel.multi", { count: selection.length })}
            </div>
            <div className="text-xs text-muted-foreground">
              {formatSize(totalSize)}
            </div>
            <ul className="w-full space-y-1 text-left text-xs text-muted-foreground">
              {selection.slice(0, 6).map((item) => (
                <li key={item.path} className="truncate">
                  {item.name}
                </li>
              ))}
              {selection.length > 6 && (
                <li>+{selection.length - 6}</li>
              )}
            </ul>
            <p className="text-xs text-muted-foreground">{t("rightpanel.multiHint")}</p>
          </div>
        )}

        {entry && (
          <div className="min-h-0 flex-1 overflow-y-auto p-3">
            <FilePreview entry={entry} color={color} />

            <div className="mt-3">
              <div className="break-all text-sm font-medium">{entry.name}</div>
              <div className="mt-1 space-y-0.5">
                <InfoRow label={t("common.type")}>
                  {entry.is_dir ? t("rightpanel.directory") : entry.file_type || "—"}
                </InfoRow>
                <InfoRow label={t("common.size")}>
                  {entry.is_dir ? "—" : formatSize(entry.size)}
                </InfoRow>
                <InfoRow label={t("common.modified")}>
                  {formatDate(entry.modified)}
                </InfoRow>
                <InfoRow label={t("dialog.path")}>{entry.path}</InfoRow>
              </div>
            </div>

            <div className="mt-3 flex gap-2">
              <Button
                variant="outline"
                size="sm"
                className="flex-1"
                onClick={() => actions.preview(entry)}
              >
                {entry.is_dir ? t("common.open") : t("rightpanel.openPreview")}
              </Button>
              <Button
                variant="outline"
                size="sm"
                className="flex-1"
                onClick={() => actions.properties()}
              >
                {t("rightpanel.properties")}
              </Button>
            </div>
          </div>
        )}
      </div>
    </aside>
  );
}
