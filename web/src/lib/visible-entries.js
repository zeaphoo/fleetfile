/** Dotfiles are treated as hidden entries (POSIX convention). */
export const isHiddenEntry = (entry) =>
  String(entry?.name || "").startsWith(".");

/**
 * Apply the hidden-file preference and the type-ahead filter.
 * Keep this in one place so every view reports the same visible set.
 */
export function filterEntries(entries, query, { showHidden = false } = {}) {
  const list = showHidden
    ? entries
    : entries.filter((entry) => !isHiddenEntry(entry));
  const q = (query || "").trim().toLowerCase();
  if (!q) return list;
  return list.filter(
    (e) =>
      e.name.toLowerCase().includes(q) ||
      (e.file_type || "").toLowerCase().includes(q),
  );
}
