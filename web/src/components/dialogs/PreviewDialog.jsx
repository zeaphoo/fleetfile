import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { useDialogStore } from "@/store/dialog-store";
import { api, errMsg } from "@/lib/api";

const TEXT_TYPES = ["text", "code", "file"];
// Syntax highlighting is expensive; large files fall back to plain text so the
// dialog opens as fast as Quick Look while highlighting finishes later.
const HIGHLIGHT_LIMIT = 120_000;
const AUTO_HIGHLIGHT_LIMIT = 50_000;

const EXT_LANG = {
  js: "javascript", mjs: "javascript", cjs: "javascript", jsx: "javascript",
  ts: "typescript", tsx: "typescript",
  rs: "rust", py: "python", rb: "ruby", go: "go", java: "java",
  c: "c", h: "c", cpp: "cpp", hpp: "cpp", cs: "csharp",
  php: "php", sh: "bash", bash: "bash", zsh: "bash",
  html: "xml", htm: "xml", xml: "xml", svg: "xml",
  css: "css", scss: "css", less: "css",
  json: "json", yml: "yaml", yaml: "yaml", toml: "ini", ini: "ini",
  md: "markdown", markdown: "markdown", sql: "sql",
  vue: "xml", svelte: "xml",
};

function highlight(code, lang) {
  // dynamic import keeps the hljs bundle lazy
  return import("highlight.js/lib/common").then((hljs) => {
    if (lang && hljs.default.getLanguage(lang)) {
      return hljs.default.highlight(code, { language: lang }).value;
    }
    if (code.length > AUTO_HIGHLIGHT_LIMIT) return null;
    return hljs.default.highlightAuto(code).value;
  }).catch(() => null);
}

export function PreviewDialog({ entry }) {
  const { t } = useTranslation();
  const close = useDialogStore((s) => s.close);
  const [text, setText] = useState(null);
  const [truncated, setTruncated] = useState(false);
  const [error, setError] = useState(null);
  const [html, setHtml] = useState(null);
  const [loading, setLoading] = useState(false);

  const isImage = entry.file_type === "image";
  const isVideo = entry.file_type === "video";
  const isAudio = entry.file_type === "audio";
  const isPdf = /\.pdf$/i.test(entry.name);
  const isOffice = /\.(docx|odt|xlsx|ods)$/i.test(entry.name);
  const isText = !isImage && !isVideo && !isAudio && !isPdf && !isOffice && TEXT_TYPES.includes(entry.file_type);
  const [office, setOffice] = useState(null);

  const lang = useMemo(() => {
    const dot = entry.name.lastIndexOf(".");
    const ext = dot >= 0 ? entry.name.slice(dot + 1).toLowerCase() : "";
    return EXT_LANG[ext];
  }, [entry.name]);

  useEffect(() => {
    setText(null);
    setHtml(null);
    setTruncated(false);
    setError(null);
    setLoading(isText);
    if (!isText) return;
    let cancelled = false;
    let idleId = null;
    api
      .readTextFile(entry.path)
      .then((r) => {
        if (cancelled) return;
        setText(r.content);
        setTruncated(r.truncated);
        setLoading(false);
        if (!r.content || r.content.length > HIGHLIGHT_LIMIT) return;
        const run = () => {
          highlight(r.content, lang).then((h) => {
            if (!cancelled && h != null) setHtml(h);
          });
        };
        // Let the plain text paint first; highlight is progressive enhancement.
        if (typeof requestIdleCallback === "function") {
          idleId = requestIdleCallback(run, { timeout: 600 });
        } else {
          idleId = setTimeout(run, 0);
        }
      })
      .catch((e) => {
        if (cancelled) return;
        setLoading(false);
        setError(errMsg(e));
      });
    return () => {
      cancelled = true;
      if (idleId != null) {
        if (typeof cancelIdleCallback === "function") cancelIdleCallback(idleId);
        else clearTimeout(idleId);
      }
    };
  }, [entry.path, isText, lang]);

  useEffect(() => {
    setOffice(null);
    if (!isOffice) return;
    let cancelled = false;
    api
      .officeText(entry.path)
      .then((r) => !cancelled && setOffice(r))
      .catch((e) => !cancelled && setError(errMsg(e)));
    return () => {
      cancelled = true;
    };
  }, [entry.path, isOffice]);

  const asset = api.assetUrl(entry.path);

  return (
    <Dialog open onOpenChange={() => close()}>
      <DialogContent className="max-w-[calc(100vw-2rem)] sm:max-w-[min(1100px,calc(100vw-4rem))]">
        <DialogHeader>
          <DialogTitle className="truncate pr-8 text-base">{entry.name}</DialogTitle>
        </DialogHeader>
        <div className="max-h-[78vh] overflow-auto">
          {loading && (
            <p className="p-4 text-sm text-muted-foreground">{t("common.loading")}</p>
          )}
          {error && <p className="p-4 text-sm text-destructive">{error}</p>}
          {isImage && (
            <img src={asset} alt={entry.name} className="mx-auto max-h-[72vh] object-contain" />
          )}
          {isVideo && <video src={asset} controls className="mx-auto max-h-[72vh]" />}
          {isPdf && (
            <iframe
              src={asset}
              title={entry.name}
              className="h-[65vh] w-full rounded-md border bg-white"
            />
          )}
          {isOffice && office && (
            <pre className="whitespace-pre-wrap break-all rounded-md bg-muted p-3 font-mono text-xs">
              {office.content}
              {office.truncated && "\n\n…"}
            </pre>
          )}
          {isAudio && <audio src={asset} controls className="w-full" />}
          {isText && html != null && (
            <div
              className="hljs-code rounded-md bg-muted p-3 text-xs"
              dangerouslySetInnerHTML={{ __html: html }}
            />
          )}
          {isText && html == null && text != null && (
            <pre className="whitespace-pre-wrap break-all rounded-md bg-muted p-3 font-mono text-xs">
              {text}
            </pre>
          )}
          {isText && truncated && (
            <p className="p-2 text-xs text-muted-foreground">{t("dialog.truncated")}</p>
          )}
          {!isImage && !isVideo && !isAudio && !isPdf && !isOffice && !isText && !error && (
            <p className="p-4 text-sm text-muted-foreground">{t("dialog.previewNotSupported")}</p>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
