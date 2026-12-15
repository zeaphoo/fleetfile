import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Plus, TerminalSquare, X } from "lucide-react";
import { useFileStore } from "@/store/file-store";
import { uid } from "@/store/ids";
import { Terminal } from "@/components/Terminal";

const HEIGHT_KEY = "fleetfile:terminalHeight";
const DEFAULT_HEIGHT = 256;
const MIN_HEIGHT = 120;

function clampHeight(height) {
  const max = Math.max(MIN_HEIGHT, window.innerHeight - 180);
  return Math.min(max, Math.max(MIN_HEIGHT, Math.round(height)));
}

function loadHeight() {
  try {
    const saved = Number(localStorage.getItem(HEIGHT_KEY));
    if (Number.isFinite(saved) && saved > 0) return clampHeight(saved);
  } catch {
    /* noop */
  }
  return clampHeight(DEFAULT_HEIGHT);
}

/**
 * Bottom terminal panel with tabs.
 * The panel is kept mounted while hidden so its shells survive toggling the
 * toolbar button; closing a tab (or the last tab) kills that shell.
 */
export function TerminalPanel({ open, onClose }) {
  const { t } = useTranslation();
  const wsUrl = `${window.location.protocol === "https:" ? "wss" : "ws"}://${window.location.host}/api/pty`;
  const [height, setHeight] = useState(loadHeight);
  const heightRef = useRef(height);
  const dragRef = useRef(null);
  const nextSeqRef = useRef(1);
  const [tabs, setTabs] = useState([]);
  const [activeId, setActiveId] = useState(null);

  const makeTab = () => ({
    id: uid("term"),
    seq: nextSeqRef.current++,
    cwd: useFileStore.getState().activeTab()?.cwd || "/",
  });

  // Lazily create the first shell the first time the panel is shown.
  useEffect(() => {
    if (!open || tabs.length > 0) return;
    const tab = makeTab();
    setTabs([tab]);
    setActiveId(tab.id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, tabs.length]);

  const addTab = () => {
    const tab = makeTab();
    setTabs((prev) => [...prev, tab]);
    setActiveId(tab.id);
  };

  const closeTab = (id) => {
    const index = tabs.findIndex((tab) => tab.id === id);
    if (index < 0) return;
    const next = tabs.filter((tab) => tab.id !== id);
    setTabs(next);
    if (activeId === id) {
      setActiveId(next[Math.min(index, next.length - 1)]?.id ?? null);
    }
    if (next.length === 0) onClose?.();
  };

  const persistHeight = (value) => {
    try {
      localStorage.setItem(HEIGHT_KEY, String(value));
    } catch {
      /* noop */
    }
  };

  const updateHeight = (value) => {
    const next = clampHeight(value);
    heightRef.current = next;
    setHeight(next);
    return next;
  };

  const onPointerDown = (e) => {
    if (e.pointerType === "mouse" && e.button !== 0) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    dragRef.current = {
      startY: e.clientY,
      startHeight: height,
    };
    document.body.style.cursor = "row-resize";
  };

  const onPointerMove = (e) => {
    if (!dragRef.current) return;
    const delta = dragRef.current.startY - e.clientY;
    updateHeight(dragRef.current.startHeight + delta);
  };

  const finishDrag = (e) => {
    if (!dragRef.current) return;
    dragRef.current = null;
    document.body.style.cursor = "";
    persistHeight(heightRef.current);
    try {
      if (e.currentTarget.hasPointerCapture(e.pointerId)) {
        e.currentTarget.releasePointerCapture(e.pointerId);
      }
    } catch {
      /* noop */
    }
  };

  const onHandleKeyDown = (e) => {
    if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
    e.preventDefault();
    const step = e.shiftKey ? 48 : 16;
    const next = updateHeight(heightRef.current + (e.key === "ArrowUp" ? step : -step));
    persistHeight(next);
  };

  return (
    <div
      className={open ? "flex shrink-0 flex-col overflow-hidden" : "hidden"}
      style={{ height, maxHeight: "calc(100vh - 180px)" }}
    >
      <div
        role="separator"
        aria-orientation="horizontal"
        aria-label={t("terminal.resize")}
        aria-valuenow={height}
        aria-valuemin={MIN_HEIGHT}
        tabIndex={0}
        title={t("terminal.resize")}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={finishDrag}
        onPointerCancel={finishDrag}
        onLostPointerCapture={() => {
          if (dragRef.current) {
            dragRef.current = null;
            document.body.style.cursor = "";
            persistHeight(heightRef.current);
          }
        }}
        onKeyDown={onHandleKeyDown}
        className="group flex h-1.5 shrink-0 cursor-row-resize touch-none items-center justify-center border-t outline-none hover:bg-accent focus-visible:bg-accent"
      >
        <span className="h-0.5 w-8 rounded-full bg-border transition-colors group-hover:bg-muted-foreground/60" />
      </div>

      <div className="flex items-center gap-1 border-b bg-muted/30 px-1.5 py-1">
        <div className="flex min-w-0 flex-1 items-center gap-0.5 overflow-x-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
          {tabs.map((tab) => {
            const active = tab.id === activeId;
            return (
              <div
                key={tab.id}
                className={`group flex h-6 shrink-0 items-center rounded text-xs transition-colors ${
                  active
                    ? "bg-background text-foreground shadow-sm"
                    : "text-muted-foreground hover:bg-accent hover:text-foreground"
                }`}
                title={tab.cwd}
              >
                <button
                  className="flex h-full min-w-0 items-center gap-1.5 pl-2 pr-1"
                  onClick={() => setActiveId(tab.id)}
                >
                  <TerminalSquare className="h-3.5 w-3.5 shrink-0" />
                  <span className="max-w-32 truncate">
                    {t("terminal.tabTitle", { index: tab.seq })}
                  </span>
                </button>
                <button
                  className="mr-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded hover:bg-accent-foreground/10"
                  title={t("terminal.closeTab")}
                  aria-label={t("terminal.closeTab")}
                  onClick={() => closeTab(tab.id)}
                >
                  <X className="h-3 w-3" />
                </button>
              </div>
            );
          })}
        </div>
        <button
          className="flex h-6 w-6 shrink-0 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
          title={t("terminal.newTab")}
          aria-label={t("terminal.newTab")}
          onClick={addTab}
        >
          <Plus className="h-3.5 w-3.5" />
        </button>
        <button
          className="flex h-6 w-6 shrink-0 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
          title={t("terminal.closePanel")}
          aria-label={t("terminal.closePanel")}
          onClick={onClose}
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>

      <div className="relative min-h-0 flex-1">
        {tabs.map((tab) => (
          <div
            key={tab.id}
            className={tab.id === activeId ? "h-full w-full" : "hidden"}
          >
            <Terminal
              wsUrl={wsUrl}
              sessionId={tab.id}
              cwd={tab.cwd}
              active={open && tab.id === activeId}
            />
          </div>
        ))}
      </div>
    </div>
  );
}
