import { useEffect, useRef, useState } from "react";
import { Terminal as XTerm } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";

const DARK_THEME = {
  background: "#111318",
  foreground: "#d7dce5",
  cursor: "#60a5fa",
  selectionBackground: "#365b8a",
  black: "#1d222b",
  red: "#f87171",
  green: "#4ade80",
  yellow: "#facc15",
  blue: "#60a5fa",
  magenta: "#c084fc",
  cyan: "#22d3ee",
  white: "#e5e7eb",
  brightBlack: "#6b7280",
  brightRed: "#fca5a5",
  brightGreen: "#86efac",
  brightYellow: "#fde047",
  brightBlue: "#93c5fd",
  brightMagenta: "#d8b4fe",
  brightCyan: "#67e8f9",
  brightWhite: "#ffffff",
};

const LIGHT_THEME = {
  background: "#fbfbfc",
  foreground: "#24292f",
  cursor: "#2563eb",
  cursorAccent: "#fbfbfc",
  selectionBackground: "#bfd7fb",
  black: "#24292f",
  red: "#cf222e",
  green: "#116329",
  yellow: "#7d4e00",
  blue: "#0969da",
  magenta: "#8250df",
  cyan: "#1b7c83",
  white: "#6e7781",
  brightBlack: "#57606a",
  brightRed: "#a40e26",
  brightGreen: "#1a7f37",
  brightYellow: "#633c01",
  brightBlue: "#218bff",
  brightMagenta: "#a475f9",
  brightCyan: "#3192aa",
  brightWhite: "#57606a",
};

const isDarkTheme = () => document.documentElement.classList.contains("dark");
const terminalTheme = () => (isDarkTheme() ? DARK_THEME : LIGHT_THEME);

/**
 * xterm-backed terminal wired to FleetFile's pty WebSocket.
 * Input, paste, selection, ANSI colors and terminal emulation are handled by
 * xterm; FitAddon + ResizeObserver keep the PTY size in sync with the panel.
 */
export function Terminal({ wsUrl, sessionId, cwd, cols, rows, onExit, active = true }) {
  const hostRef = useRef(null);
  const terminalRef = useRef(null);
  const fitRef = useRef(() => {});
  const [dark, setDark] = useState(isDarkTheme);

  useEffect(() => {
    const observer = new MutationObserver(() => setDark(isDarkTheme()));
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["class"],
    });
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (terminalRef.current) {
      terminalRef.current.options.theme = terminalTheme();
    }
  }, [dark]);

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;

    const terminal = new XTerm({
      cursorBlink: true,
      fontFamily: "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
      fontSize: 13,
      lineHeight: 1.2,
      scrollback: 5000,
      theme: terminalTheme(),
    });
    terminalRef.current = terminal;

    const fitAddon = new FitAddon();
    terminal.loadAddon(fitAddon);
    terminal.open(host);

    terminal.attachCustomKeyEventHandler((event) => {
      if (event.type !== "keydown") return true;
      const key = event.key.toLowerCase();
      if ((event.ctrlKey || event.metaKey) && key === "v") return false;
      if ((event.ctrlKey || event.metaKey) && key === "c" && terminal.hasSelection())
        return false;
      return true;
    });

    const fit = () => {
      if (!host.offsetWidth || !host.offsetHeight) return;
      try {
        fitAddon.fit();
      } catch {
        /* layout not ready yet */
      }
    };
    fitRef.current = fit;
    fit();

    const ws = new WebSocket(wsUrl);
    let exited = false;
    let connected = false;

    const send = (payload) => {
      if (ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify(payload));
    };

    ws.onopen = () => {
      fit();
      send({
        type: "spawn",
        id: sessionId,
        cwd: cwd || "/",
        cols: Math.max(2, terminal.cols || cols || 80),
        rows: Math.max(2, terminal.rows || rows || 24),
      });
      connected = true;
      if (active) terminal.focus();
    };

    ws.onmessage = (event) => {
      let msg;
      try {
        msg = JSON.parse(event.data);
      } catch {
        return;
      }
      if (msg.type === "output") {
        terminal.write(msg.data);
      } else if (msg.type === "exit") {
        exited = true;
        onExit?.(msg.code);
      }
    };

    const dataDisposable = terminal.onData((data) => {
      if (!exited) send({ type: "write", id: sessionId, data });
    });

    const resizeDisposable = terminal.onResize(({ cols: c, rows: r }) => {
      if (!exited && connected) {
        send({
          type: "resize",
          id: sessionId,
          cols: Math.max(2, c),
          rows: Math.max(2, r),
        });
      }
    });

    const resizeObserver = new ResizeObserver(fit);
    resizeObserver.observe(host);

    return () => {
      resizeObserver.disconnect();
      dataDisposable.dispose();
      resizeDisposable.dispose();
      try {
        if (ws.readyState === WebSocket.OPEN) {
          ws.send(JSON.stringify({ type: "kill", id: sessionId }));
        }
      } catch {
        /* noop */
      }
      ws.close();
      terminal.dispose();
      terminalRef.current = null;
      fitRef.current = () => {};
    };
    // The terminal stays bound to its initial session; cwd changes only affect
    // the header label, matching the previous behavior.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [wsUrl, sessionId]);

  useEffect(() => {
    if (!active) return;
    fitRef.current();
    terminalRef.current?.focus();
  }, [active]);

  return (
    <div
      className="ff-terminal h-full w-full overflow-hidden p-2"
      style={{
        backgroundColor: dark ? DARK_THEME.background : LIGHT_THEME.background,
        colorScheme: dark ? "dark" : "light",
      }}
      onClick={() => {
        terminalRef.current?.focus();
      }}
    >
      <div ref={hostRef} className="h-full w-full" />
    </div>
  );
}
