import { create } from "zustand";
import { api, errMsg } from "@/lib/api";
import { syncWatches } from "@/lib/ws";
import { usePlacesStore } from "@/store/places-store";
import { useSettingsStore } from "@/store/settings-store";
import { filterEntries } from "@/lib/visible-entries";
import { uid, claimUniqueIds } from "@/store/ids";

const SESSION_KEY = "fleetfile:session";

const makeTab = () => {
  // Apply user defaults (from settings) to freshly created tabs.
  let defaults = { sortBy: "name", viewMode: "grid" };
  try {
    const raw = localStorage.getItem("fleetfile:settings");
    if (raw) {
      const s = JSON.parse(raw);
      defaults = {
        sortBy: s.defaultSort || "name",
        viewMode: s.defaultView || "grid",
      };
    }
  } catch {
    /* noop */
  }
  return {
    id: uid("t"),
    cwd: null,
    entries: [],
    loading: false,
    error: null,
    history: [],
    historyIndex: -1,
    selection: [],
    sortBy: defaults.sortBy,
    sortOrder: "asc",
    groupByDate: false,
    viewMode: defaults.viewMode, // 'grid' | 'list' | 'gallery' | 'column' | 'details'
    filter: "",
    page: "explorer", // 'explorer' | 'trash'
  };
};

const makePane = () => {
  const tab = makeTab();
  return { id: uid("p"), tabs: [tab], activeTabId: tab.id };
};

function persistSession(panes, activePaneId) {
  try {
    const data = {
      version: 1,
      activePaneId,
      panes: panes.map((p) => ({
        id: p.id,
        activeTabId: p.activeTabId,
        tabs: p.tabs.map((t) => ({
          id: t.id,
          cwd: t.cwd,
          page: t.page,
          viewMode: t.viewMode,
          sortBy: t.sortBy,
          sortOrder: t.sortOrder,
          groupByDate: t.groupByDate,
        })),
      })),
    };
    localStorage.setItem(SESSION_KEY, JSON.stringify(data));
  } catch {
    /* storage unavailable */
  }
}

function restoreSession() {
  try {
    const raw = localStorage.getItem(SESSION_KEY);
    if (!raw) return null;
    const data = JSON.parse(raw);
    if (!data || !Array.isArray(data.panes) || data.panes.length === 0) return null;
    return data;
  } catch {
    return null;
  }
}

const parentOf = (path) => {
  const trimmed = String(path || "").replace(/[\\/]+$/, "");
  const idx = Math.max(trimmed.lastIndexOf("/"), trimmed.lastIndexOf("\\"));
  if (idx <= 0) return trimmed.startsWith("\\\\") ? "\\\\" : "/";
  return trimmed.slice(0, idx);
};

/**
 * Smart per-folder defaults (mirrors Xplorer): Downloads / Desktop /
 * Documents default to date-grouped, newest-first.
 */
const smartDefaults = (path) => {
  const lower = String(path || "").toLowerCase().replace(/\\/g, "/");
  if (/(downloads|desktop|documents)\/?$/.test(lower)) {
    return {
      sort_by: "dateModified",
      sort_order: "desc",
      group_by_date: true,
    };
  }
  return null;
};

export const useFileStore = create((set, get) => {
  const findPane = (s, paneId) =>
    s.panes?.find((p) => p.id === paneId) ||
    s.panes?.find((p) => p.id === s.activePaneId) ||
    s.panes?.[0];

  const findTab = (s, tabId) => {
    for (const p of s.panes || []) {
      const t = p.tabs.find((t) => t.id === tabId);
      if (t) return t;
    }
    return null;
  };

  const patchTab = (s, tabId, patch) => ({
    panes: (s.panes || []).map((p) => ({
      ...p,
      tabs: p.tabs.map((t) => (t.id === tabId ? { ...t, ...patch } : t)),
    })),
  });

  let persistTimer = null;
  const persist = () => {
    clearTimeout(persistTimer);
    persistTimer = setTimeout(() => {
      const s = get();
      if (s.panes?.length) persistSession(s.panes, s.activePaneId);
    }, 300);
  };

  const syncWatchesNow = () => {
    const s = get();
    const paths = [];
    for (const p of s.panes || []) {
      for (const t of p.tabs) {
        if (t.page === "explorer" && t.cwd) paths.push(t.cwd);
      }
    }
    syncWatches(paths);
  };

  const loadDir = async (path, tabId, { silent = false } = {}) => {
    set((s) => patchTab(s, tabId, { loading: true, error: null }));
    try {
      const entries = await api.readDir(path);
      set((s) =>
        patchTab(s, tabId, { cwd: path, entries, loading: false, selection: [] }),
      );
      applyFolderSettings(get().tabById(tabId));
      if (!silent) syncWatchesNow();
    } catch (e) {
      set((s) => patchTab(s, tabId, { error: errMsg(e), loading: false }));
    }
  };

  /** Resolve a tab id, defaulting to the active tab. */
  const resolveTab = (tabId) => (tabId ? findTab(get(), tabId) : get().activeTab());

  /**
   * Apply per-folder settings (view mode / sort / group) to a tab:
   * server-saved settings first, then smart defaults (Downloads/Desktop/
   * Documents → date-grouped, newest first).
   */
  const applyFolderSettings = (tab) => {
    if (!tab || !tab.cwd || tab.page !== "explorer") return;
    const s = get();
    const saved = s.folderViews?.[tab.cwd];
    const smart = smartDefaults(tab.cwd);
    const patch = {};
    if (saved?.view_mode) patch.viewMode = saved.view_mode;
    else if (smart?.view_mode) patch.viewMode = smart.view_mode;
    if (saved?.sort_by) patch.sortBy = saved.sort_by;
    else if (smart?.sort_by) patch.sortBy = smart.sort_by;
    if (saved?.sort_order) patch.sortOrder = saved.sort_order;
    else if (smart?.sort_order) patch.sortOrder = smart.sort_order;
    if (saved?.group_by_date != null) patch.groupByDate = !!saved.group_by_date;
    else if (smart?.group_by_date != null) patch.groupByDate = smart.group_by_date;
    if (Object.keys(patch).length) {
      set((st) => patchTab(st, tab.id, patch));
    }
  };

  return {
    panes: null,
    activePaneId: null,
    drives: [],
    userDirs: null,
    /** Per-folder view settings loaded from the backend (path -> {view_mode, sort_by, sort_order, group_by_date}). */
    folderViews: {},
    /** Folder color labels from the backend (path -> color id). */
    folderColors: {},

    // ── Derived accessors ────────────────────────────────────────────────
    activePane: () => findPane(get()),
    activeTab: () => {
      const s = get();
      const pane = findPane(s);
      return pane?.tabs.find((t) => t.id === pane.activeTabId) || pane?.tabs[0] || null;
    },
    tabById: (tabId) => findTab(get(), tabId),

    // ── Boot ─────────────────────────────────────────────────────────────
    async init() {
      if (get().panes) return; // already booted
      try {
        const [drives, userDirs, prefs] = await Promise.all([
          api.listDrives(),
          api.userDirs(),
          api.getPreferences().catch(() => ({ folder_views: {}, folder_colors: {} })),
        ]);
        const saved = restoreSession();
        let restore = saved;
        try {
          const raw = localStorage.getItem("fleetfile:settings");
          if (raw) restore = restore && JSON.parse(raw).restoreSession !== false;
        } catch {
          /* noop */
        }
        let panes;
        let activePaneId;
        if (restore) {
          panes = saved.panes.map((p) => ({
            id: p.id,
            activeTabId: p.activeTabId,
            tabs: p.tabs.map((t) => ({ ...makeTab(), ...t })),
          }));
          claimUniqueIds(panes);
          activePaneId = saved.activePaneId;
          if (!panes.some((p) => p.id === activePaneId)) activePaneId = panes[0].id;
        } else {
          const p = makePane();
          panes = [p];
          activePaneId = p.id;
        }
        set({
          panes,
          activePaneId,
          drives,
          userDirs,
          folderViews: prefs.folder_views || {},
          folderColors: prefs.folder_colors || {},
        });
        const home = userDirs.home;
        for (const pane of panes) {
          for (const tab of pane.tabs) {
            await loadDir(tab.cwd || home, tab.id, { silent: true });
          }
        }
        syncWatchesNow();
      } catch (e) {
        set({ error: errMsg(e) });
      }
    },

    // ── Navigation ───────────────────────────────────────────────────────
    async navigate(path, tabId) {
      const tab = resolveTab(tabId);
      if (!tab) return;
      const { history, historyIndex } = tab;
      set((s) => patchTab(s, tab.id, { loading: true, error: null }));
      try {
        const entries = await api.readDir(path);
        const newHistory = [...history.slice(0, historyIndex + 1), path];
        set((s) =>
          patchTab(s, tab.id, {
            cwd: path,
            entries,
            loading: false,
            page: "explorer",
            history: newHistory,
            historyIndex: newHistory.length - 1,
            selection: [],
            filter: "",
          }),
        );
        applyFolderSettings(get().tabById(tab.id));
        persist();
        syncWatchesNow();
        // record recent-folder visit
        usePlacesStore.getState().visit(path);
      } catch (e) {
        set((s) => patchTab(s, tab.id, { error: errMsg(e), loading: false }));
      }
    },

    loadDir(path, tabId, opts) {
      return loadDir(path, tabId, opts);
    },

    back(tabId) {
      const tab = resolveTab(tabId);
      if (!tab || tab.historyIndex <= 0) return;
      const idx = tab.historyIndex - 1;
      set((s) => patchTab(s, tab.id, { historyIndex: idx }));
      loadDir(tab.history[idx], tab.id);
    },

    forward(tabId) {
      const tab = resolveTab(tabId);
      if (!tab || tab.historyIndex >= tab.history.length - 1) return;
      const idx = tab.historyIndex + 1;
      set((s) => patchTab(s, tab.id, { historyIndex: idx }));
      loadDir(tab.history[idx], tab.id);
    },

    up(tabId) {
      const tab = resolveTab(tabId);
      if (!tab || !tab.cwd) return;
      const parent = parentOf(tab.cwd);
      if (parent !== tab.cwd) get().navigate(parent, tab.id);
    },

    refresh(tabId) {
      const tab = resolveTab(tabId);
      if (tab && tab.cwd) loadDir(tab.cwd, tab.id);
    },

    // ── Active-tab settings ──────────────────────────────────────────────
    /** Persist a per-folder setting change to the server (best-effort). */
    saveFolderSetting(path, patch) {
      if (!path) return;
      api.putFolderView(path, patch).catch(() => {
        /* server may be unreachable; local state still works */
      });
      set((s) => ({
        folderViews: {
          ...s.folderViews,
          [path]: { ...(s.folderViews[path] || {}), ...patch },
        },
      }));
    },

    setSort(sortBy, tabId) {
      const tab = resolveTab(tabId);
      if (!tab) return;
      const patch =
        tab.sortBy === sortBy
          ? { sortOrder: tab.sortOrder === "asc" ? "desc" : "asc" }
          : { sortBy, sortOrder: "asc" };
      set((s) => patchTab(s, tab.id, patch));
      persist();
      get().saveFolderSetting(tab.cwd, {
        sort_by: patch.sortBy ?? tab.sortBy,
        sort_order: patch.sortOrder,
      });
    },

    toggleGroupByDate(tabId) {
      const tab = resolveTab(tabId);
      if (!tab) return;
      set((s) => patchTab(s, tab.id, { groupByDate: !tab.groupByDate }));
      persist();
      get().saveFolderSetting(tab.cwd, { group_by_date: !tab.groupByDate });
    },

    setFilter(q, tabId) {
      const tab = resolveTab(tabId);
      if (!tab) return;
      set((s) => patchTab(s, tab.id, { filter: q }));
    },

    setViewMode(mode, tabId) {
      const tab = resolveTab(tabId);
      if (!tab) return;
      set((s) => patchTab(s, tab.id, { viewMode: mode }));
      persist();
      get().saveFolderSetting(tab.cwd, { view_mode: mode });
    },

    // ── Folder colors (persisted server-side) ─────────────────────────
    setFolderColor(path, colorId) {
      if (!path) return;
      api.putFolderColor(path, colorId).catch(() => {});
      set((s) => ({ folderColors: { ...s.folderColors, [path]: colorId } }));
    },

    removeFolderColor(path) {
      if (!path) return;
      api.deleteFolderColor(path).catch(() => {});
      set((s) => {
        const next = { ...s.folderColors };
        delete next[path];
        return { folderColors: next };
      });
    },

    folderColorOf: (path) => get().folderColors?.[path] || null,

    setPage(page, tabId) {
      const tab = resolveTab(tabId);
      if (!tab) return;
      set((s) => patchTab(s, tab.id, { page }));
      persist();
    },

    openTrash(tabId) {
      const tab = resolveTab(tabId);
      if (!tab) return;
      set((s) => patchTab(s, tab.id, { page: "trash", selection: [] }));
    },

    // ── Selection ────────────────────────────────────────────────────────
    select(entry, { ctrl = false, shift = false } = {}, tabId) {
      const tab = resolveTab(tabId);
      if (!tab) return;
      const { selection, entries } = tab;
      if (ctrl) {
        const exists = selection.some((e) => e.path === entry.path);
        set((s) =>
          patchTab(s, tab.id, {
            selection: exists
              ? selection.filter((e) => e.path !== entry.path)
              : [...selection, entry],
          }),
        );
      } else if (shift && selection.length > 0) {
        const anchor = selection[selection.length - 1];
        const i1 = entries.findIndex((e) => e.path === anchor.path);
        const i2 = entries.findIndex((e) => e.path === entry.path);
        if (i1 >= 0 && i2 >= 0) {
          const [lo, hi] = i1 < i2 ? [i1, i2] : [i2, i1];
          set((s) => patchTab(s, tab.id, { selection: entries.slice(lo, hi + 1) }));
        }
      } else {
        set((s) => patchTab(s, tab.id, { selection: [entry] }));
      }
    },

    selectIndex(index, tabId) {
      const tab = resolveTab(tabId);
      if (!tab || index < 0 || index >= tab.entries.length) return;
      set((s) => patchTab(s, tab.id, { selection: [tab.entries[index]] }));
    },

    selectAll(tabId) {
      const tab = resolveTab(tabId);
      if (!tab) return;
      const showHidden = useSettingsStore.getState().showHidden;
      set((s) =>
        patchTab(s, tab.id, {
          selection: filterEntries(tab.entries, "", { showHidden }),
        }),
      );
    },

    clearSelection(tabId) {
      const tab = resolveTab(tabId);
      if (!tab) return;
      set((s) => patchTab(s, tab.id, { selection: [] }));
    },

    // ── Tabs ─────────────────────────────────────────────────────────────
    newTab(paneId, cwd) {
      const s = get();
      const pane = findPane(s, paneId);
      if (!pane) return;
      const tab = makeTab();
      const src = pane.tabs.find((t) => t.id === pane.activeTabId) || pane.tabs[0];
      tab.cwd = cwd ?? src?.cwd ?? null;
      tab.viewMode = src?.viewMode ?? "grid";
      set({
        panes: s.panes.map((p) =>
          p.id === pane.id ? { ...p, tabs: [...p.tabs, tab], activeTabId: tab.id } : p,
        ),
      });
      if (tab.cwd) loadDir(tab.cwd, tab.id);
      persist();
    },

    closeTab(paneId, tabId) {
      const s = get();
      const pane = findPane(s, paneId);
      if (!pane) return;
      const idx = pane.tabs.findIndex((t) => t.id === tabId);
      if (idx < 0) return;
      // 分栏的最后一个 tab：还有别的分栏时把它收起来，只剩一个分栏时
      // 保持不动（TabBar 也不会给最后一个 tab 显示关闭按钮）。
      if (pane.tabs.length <= 1) {
        if ((s.panes?.length || 0) > 1) get().closePane(pane.id);
        return;
      }
      const tabs = pane.tabs.filter((t) => t.id !== tabId);
      const activeTabId =
        pane.activeTabId === tabId
          ? (tabs[Math.max(0, idx - 1)] || tabs[0]).id
          : pane.activeTabId;
      set({
        panes: s.panes.map((p) =>
          p.id === pane.id ? { ...p, tabs, activeTabId } : p,
        ),
      });
      persist();
      syncWatchesNow();
    },

    setActiveTab(paneId, tabId) {
      const s = get();
      set({
        panes: s.panes.map((p) =>
          p.id === paneId ? { ...p, activeTabId: tabId } : p,
        ),
        activePaneId: paneId,
      });
      syncWatchesNow();
    },

    duplicateTab(paneId, tabId) {
      const s = get();
      const pane = findPane(s, paneId);
      if (!pane) return;
      const src = pane.tabs.find((t) => t.id === tabId) || pane.tabs[0];
      if (!src) return;
      const copy = { ...makeTab(), ...src, id: uid("t") };
      copy.selection = [];
      copy.history = [...(src.history || [])];
      copy.entries = [...(src.entries || [])];
      const idx = pane.tabs.findIndex((t) => t.id === src.id);
      const tabs = [...pane.tabs];
      tabs.splice(idx + 1, 0, copy);
      set({
        panes: s.panes.map((p) =>
          p.id === pane.id ? { ...p, tabs, activeTabId: copy.id } : p,
        ),
      });
      persist();
    },

    // ── Panes ────────────────────────────────────────────────────────────
    splitPane(paneId) {
      const s = get();
      const pane = findPane(s, paneId);
      if (!pane) return;
      const src = pane.tabs.find((t) => t.id === pane.activeTabId) || pane.tabs[0];
      const tab = makeTab();
      tab.cwd = src?.cwd ?? null;
      tab.viewMode = src?.viewMode ?? "grid";
      const newPane = { id: uid("p"), tabs: [tab], activeTabId: tab.id };
      set({ panes: [...s.panes, newPane], activePaneId: newPane.id });
      if (tab.cwd) loadDir(tab.cwd, tab.id);
      persist();
    },

    closePane(paneId) {
      const s = get();
      if (!s.panes || s.panes.length <= 1) return;
      const panes = s.panes.filter((p) => p.id !== paneId);
      const activePaneId =
        s.activePaneId === paneId ? panes[panes.length - 1].id : s.activePaneId;
      set({ panes, activePaneId });
      persist();
      syncWatchesNow();
    },

    setActivePane(paneId) {
      set({ activePaneId: paneId });
    },

    // ── Misc ─────────────────────────────────────────────────────────────
    persist,
    syncWatches: syncWatchesNow,
  };
});
