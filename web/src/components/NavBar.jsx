import { Fragment, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  ArrowDownWideNarrow,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  CalendarDays,
  ChevronRight,
  Columns3,
  Eye,
  EyeOff,
  FileText,
  FolderTree,
  HardDrive,
  Image,
  LayoutGrid,
  List,
  PanelRight,
  Pencil,
  RefreshCw,
  Rows2,
  TerminalSquare,
  Search,
  X,
} from "lucide-react";
import { useFileStore } from "@/store/file-store";
import { useSettingsStore } from "@/store/settings-store";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

/**
 * Content-area toolbar: navigation (back/forward/up + editable breadcrumb)
 * plus view / sort / group-by-date / filter / refresh / terminal controls.
 * Theme, language and settings live in the sidebar footer.
 */
function Breadcrumb({ tab }) {
  const { t } = useTranslation();
  const navigate = useFileStore((s) => s.navigate);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const inputRef = useRef(null);
  const scrollRef = useRef(null);
  const settledRef = useRef(false);

  const startEditing = () => {
    if (!tab?.cwd) return;
    settledRef.current = false;
    setDraft(tab.cwd);
    setEditing(true);
  };

  const cancelEditing = () => {
    settledRef.current = true;
    setEditing(false);
  };

  const commit = () => {
    if (settledRef.current) return;
    settledRef.current = true;
    const path = draft.trim();
    setEditing(false);
    if (path && path !== tab.cwd) navigate(path);
  };

  useEffect(() => {
    if (editing) {
      inputRef.current?.focus();
      inputRef.current?.select();
    }
  }, [editing]);

  useEffect(() => {
    if (!editing && scrollRef.current) {
      scrollRef.current.scrollLeft = scrollRef.current.scrollWidth;
    }
  }, [tab?.cwd, editing]);

  useEffect(() => {
    const onKeyDown = (e) => {
      if (!(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== "l") return;
      const target = e.target;
      if (
        target instanceof HTMLElement &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.isContentEditable)
      ) {
        return;
      }
      e.preventDefault();
      startEditing();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  if (!tab?.cwd) return <div className="min-w-0 flex-1" />;

  const segments = [];
  let acc = "";
  for (const part of tab.cwd.split("/").filter(Boolean)) {
    acc += `/${part}`;
    segments.push({ name: part, path: acc });
  }
  const atRoot = segments.length === 0;

  return (
    <div
      className="flex h-7 min-w-0 flex-1 items-center rounded-md border bg-muted/20 pr-0.5 font-sans text-[13px] focus-within:ring-1 focus-within:ring-ring/50"
      onDoubleClick={(e) => {
        if (editing || e.target.closest("button")) return;
        startEditing();
      }}
    >
      {editing ? (
        <input
          ref={inputRef}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") commit();
            if (e.key === "Escape") {
              e.stopPropagation();
              cancelEditing();
            }
          }}
          onBlur={commit}
          aria-label={t("nav.pathLabel")}
          className="h-full w-full min-w-0 bg-transparent px-2 font-mono text-[13px] outline-none"
        />
      ) : (
        <>
          <nav
            ref={scrollRef}
            aria-label={t("nav.pathLabel")}
            className="flex min-w-0 flex-1 items-center gap-0.5 overflow-x-auto px-1 py-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
          >
            <button
              onClick={() => navigate("/")}
              title={t("nav.root")}
              aria-label={t("nav.root")}
              aria-current={atRoot ? "page" : undefined}
              className={`flex h-6 w-6 shrink-0 items-center justify-center rounded transition-colors hover:bg-accent hover:text-foreground ${
                atRoot
                  ? "bg-accent font-medium text-foreground"
                  : "text-muted-foreground"
              }`}
            >
              <HardDrive className="h-3.5 w-3.5" />
            </button>
            {segments.map((seg) => {
              const current = seg.path === tab.cwd;
              return (
                <Fragment key={seg.path}>
                  <ChevronRight
                    aria-hidden="true"
                    className="h-3.5 w-3.5 shrink-0 text-muted-foreground/50"
                  />
                  <button
                    onClick={() => navigate(seg.path)}
                    title={seg.path}
                    aria-current={current ? "page" : undefined}
                    className={`flex h-6 max-w-48 shrink-0 items-center rounded px-1.5 transition-colors hover:bg-accent hover:text-foreground ${
                      current
                        ? "bg-accent font-medium text-foreground"
                        : "text-muted-foreground"
                    }`}
                  >
                    <span className="truncate">{seg.name}</span>
                  </button>
                </Fragment>
              );
            })}
          </nav>
          <button
            onClick={startEditing}
            title={t("nav.editPath")}
            aria-label={t("nav.editPath")}
            className="flex h-6 w-6 shrink-0 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
          >
            <Pencil className="h-3.5 w-3.5" />
          </button>
        </>
      )}
    </div>
  );
}

export function NavBar({
  terminalOpen,
  onToggleTerminal,
  rightPanelOpen,
  onToggleRightPanel,
}) {
  const { t } = useTranslation();
  const store = useFileStore();
  const showHidden = useSettingsStore((s) => s.showHidden);
  const toggleShowHidden = useSettingsStore((s) => s.toggleShowHidden);
  const tab = store.activeTab();
  if (!tab) return null;

  const canBack = (tab.historyIndex || 0) > 0;
  const canForward = (tab.historyIndex || 0) < (tab.history.length || 0) - 1;

  return (
    <div className="flex items-center gap-1.5 border-b px-3 py-1.5">
      <Button
        variant="ghost"
        size="icon"
        className="h-7 w-7"
        onClick={() => store.back()}
        disabled={!canBack}
        title={t("nav.back")}
      >
        <ArrowLeft className="h-4 w-4" />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        className="h-7 w-7"
        onClick={() => store.forward()}
        disabled={!canForward}
        title={t("nav.forward")}
      >
        <ArrowRight className="h-4 w-4" />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        className="h-7 w-7"
        onClick={() => store.up()}
        title={t("nav.up")}
      >
        <ArrowUp className="h-4 w-4" />
      </Button>

      <Breadcrumb tab={tab} />

      {tab.page === "explorer" && (
        <>
          <Select value={tab.viewMode} onValueChange={(v) => store.setViewMode(v)}>
            <SelectTrigger className="h-7 w-36 shrink-0 text-xs">
              {/* 图标由选中项的 SelectItem 内容自动镜像，这里不要再加，否则会重复 */}
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="grid">
                <span className="flex items-center gap-2">
                  <LayoutGrid className="h-3.5 w-3.5" />
                  {t("nav.gridView")}
                </span>
              </SelectItem>
              <SelectItem value="list">
                <span className="flex items-center gap-2">
                  <List className="h-3.5 w-3.5" />
                  {t("nav.listView")}
                </span>
              </SelectItem>
              <SelectItem value="details">
                <span className="flex items-center gap-2">
                  <FileText className="h-3.5 w-3.5" />
                  {t("nav.detailsView")}
                </span>
              </SelectItem>
              <SelectItem value="gallery">
                <span className="flex items-center gap-2">
                  <Image className="h-3.5 w-3.5" />
                  {t("nav.galleryView")}
                </span>
              </SelectItem>
              <SelectItem value="column">
                <span className="flex items-center gap-2">
                  <Columns3 className="h-3.5 w-3.5" />
                  {t("nav.columnView")}
                </span>
              </SelectItem>
              <SelectItem value="tree">
                <span className="flex items-center gap-2">
                  <FolderTree className="h-3.5 w-3.5" />
                  {t("nav.treeView")}
                </span>
              </SelectItem>
              <SelectItem value="content">
                <span className="flex items-center gap-2">
                  <Rows2 className="h-3.5 w-3.5" />
                  {t("nav.contentView")}
                </span>
              </SelectItem>
            </SelectContent>
          </Select>

          <Select value={tab.sortBy} onValueChange={(v) => store.setSort(v)}>
            <SelectTrigger className="h-7 w-28 shrink-0 text-xs">
              <ArrowDownWideNarrow className="mr-1 h-3.5 w-3.5" />
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="name">{t("nav.byName")}</SelectItem>
              <SelectItem value="size">{t("nav.bySize")}</SelectItem>
              <SelectItem value="dateModified">{t("nav.byDate")}</SelectItem>
              <SelectItem value="type">{t("nav.byType")}</SelectItem>
            </SelectContent>
          </Select>

          <Button
            variant={tab.groupByDate ? "secondary" : "ghost"}
            size="icon"
            className="h-7 w-7 shrink-0"
            title={t("nav.groupByDate")}
            onClick={() => store.toggleGroupByDate()}
          >
            <CalendarDays className="h-4 w-4" />
          </Button>

          <Button
            variant={showHidden ? "secondary" : "ghost"}
            size="icon"
            className="h-7 w-7 shrink-0"
            title={t(showHidden ? "nav.hideHidden" : "nav.showHidden")}
            aria-label={t(showHidden ? "nav.hideHidden" : "nav.showHidden")}
            aria-pressed={!!showHidden}
            onClick={toggleShowHidden}
          >
            {showHidden ? <Eye className="h-4 w-4" /> : <EyeOff className="h-4 w-4" />}
          </Button>

          <div className="relative w-40 shrink-0">
            <Search className="pointer-events-none absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
            <Input
              className="h-7 pl-7 pr-6 text-xs"
              placeholder={t("nav.filter")}
              value={tab.filter}
              onChange={(e) => store.setFilter(e.target.value)}
            />
            {tab.filter && (
              <button
                className="absolute right-1.5 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground"
                onClick={() => store.setFilter("")}
              >
                <X className="h-3.5 w-3.5" />
              </button>
            )}
          </div>

          <Button
            variant="ghost"
            size="icon"
            className="h-7 w-7 shrink-0"
            onClick={() => store.refresh()}
            title={t("common.refresh")}
          >
            <RefreshCw className="h-4 w-4" />
          </Button>

          <Button
            variant={terminalOpen ? "secondary" : "ghost"}
            size="icon"
            className="h-7 w-7 shrink-0"
            onClick={onToggleTerminal}
            title={t("nav.terminal")}
            aria-label={t("nav.terminal")}
            aria-pressed={!!terminalOpen}
          >
            <TerminalSquare className="h-4 w-4" />
          </Button>

          <Button
            variant={rightPanelOpen ? "secondary" : "ghost"}
            size="icon"
            className="h-7 w-7 shrink-0"
            onClick={onToggleRightPanel}
            title={t("rightpanel.title")}
            aria-label={t("rightpanel.title")}
            aria-pressed={!!rightPanelOpen}
          >
            <PanelRight className="h-4 w-4" />
          </Button>
        </>
      )}
    </div>
  );
}
