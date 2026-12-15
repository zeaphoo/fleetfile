import { create } from "zustand";
import { setLanguage } from "@/i18n";

const KEY = "fleetfile:settings";

function load() {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) return { ...DEFAULTS, ...JSON.parse(raw) };
  } catch {
    /* noop */
  }
  return { ...DEFAULTS };
}

/**
 * Colour of the generic folder icon (directories the icon theme has no
 * specific badge for). Named folders such as `.git` or `src` keep the colours
 * the theme ships.
 */
export const FOLDER_ICON_COLORS = [
  { id: "amber", hex: "#e0a94a" },
  { id: "gray", hex: "#90a4ae" },
  { id: "slate", hex: "#8a94a6" },
  { id: "blue", hex: "#42a5f5" },
];

export const folderIconHex = (id) =>
  (FOLDER_ICON_COLORS.find((c) => c.id === id) || FOLDER_ICON_COLORS[0]).hex;

const DEFAULTS = {
  theme: "light", // 'light' | 'dark' | 'system'
  language: "zh", // 'zh' | 'en'
  folderIconColor: "amber", // one of FOLDER_ICON_COLORS
  defaultView: "grid", // 'grid' | 'list'
  defaultSort: "name",
  showHidden: false,
  restoreSession: true,
};

const systemPrefersDark = () =>
  typeof window !== "undefined" &&
  typeof window.matchMedia === "function" &&
  window.matchMedia("(prefers-color-scheme: dark)").matches;

/** Which of the two palettes a theme setting resolves to right now. */
export function resolveTheme(theme) {
  if (theme === "system") return systemPrefersDark() ? "dark" : "light";
  return theme === "dark" ? "dark" : "light";
}

function applyTheme(theme) {
  document.documentElement.classList.toggle("dark", resolveTheme(theme) === "dark");
}

// Only bind the system-preference listener once, no matter how often init() runs.
let systemThemeBound = false;
function watchSystemTheme(getTheme) {
  if (systemThemeBound || typeof window === "undefined") return;
  if (typeof window.matchMedia !== "function") return;
  systemThemeBound = true;
  window
    .matchMedia("(prefers-color-scheme: dark)")
    .addEventListener("change", () => {
      if (getTheme() === "system") applyTheme("system");
    });
}

export const useSettingsStore = create((set, get) => ({
  ...load(),

  init() {
    applyTheme(get().theme);
    setLanguage(get().language);
    watchSystemTheme(() => get().theme);
  },

  setTheme(theme) {
    applyTheme(theme);
    set({ theme });
    try {
      localStorage.setItem(KEY, JSON.stringify(get()));
    } catch {
      /* noop */
    }
  },

  setLanguage(lang) {
    setLanguage(lang);
    set({ language: lang });
    try {
      localStorage.setItem(KEY, JSON.stringify(get()));
    } catch {
      /* noop */
    }
  },

  setFolderIconColor(id) {
    set({ folderIconColor: id });
    try {
      localStorage.setItem(KEY, JSON.stringify(get()));
    } catch {
      /* noop */
    }
  },

  setDefaultView(view) {
    set({ defaultView: view });
    try {
      localStorage.setItem(KEY, JSON.stringify(get()));
    } catch {
      /* noop */
    }
  },

  setDefaultSort(sort) {
    set({ defaultSort: sort });
    try {
      localStorage.setItem(KEY, JSON.stringify(get()));
    } catch {
      /* noop */
    }
  },

  setShowHidden(v) {
    set({ showHidden: !!v });
    try {
      localStorage.setItem(KEY, JSON.stringify(get()));
    } catch {
      /* noop */
    }
  },

  toggleShowHidden() {
    get().setShowHidden(!get().showHidden);
  },

  setRestoreSession(v) {
    set({ restoreSession: v });
    try {
      localStorage.setItem(KEY, JSON.stringify(get()));
    } catch {
      /* noop */
    }
  },
}));
