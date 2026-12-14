/**
 * Pane / tab id generation.
 *
 * Ids must be unique across the whole store, because every mutation
 * (`patchTab`, `setActiveTab`, …) looks the target up by id. Duplicated ids
 * silently hit *both* panes, which shows up as "operations in the right pane
 * also happen in the left pane".
 *
 * Ids are random rather than sequential on purpose: sequential ids restart at 1
 * on every page load and are persisted in the saved session, so a restored `t5`
 * from a previous run collided with the freshly minted `t5`. Random ids make
 * restored and new ids coexist without any bookkeeping.
 */

const randomToken = () => {
  const c = globalThis.crypto;
  if (typeof c?.randomUUID === "function") {
    return c.randomUUID().replace(/-/g, "").slice(0, 12);
  }
  if (typeof c?.getRandomValues === "function") {
    const bytes = new Uint8Array(8);
    c.getRandomValues(bytes);
    return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  }
  // Last resort (very old engines): time + two random draws.
  return `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 8)}${Math.random()
    .toString(36)
    .slice(2, 6)}`;
};

export const uid = (prefix) => `${prefix}${randomToken()}`;

/**
 * Guarantee unique ids on restored panes/tabs (old sessions, hand-edited or
 * migrated localStorage) and repair an `activeTabId` that points nowhere.
 */
export const claimUniqueIds = (panes) => {
  const paneIds = new Set();
  const tabIds = new Set();
  for (const pane of panes) {
    if (!pane.id || paneIds.has(pane.id)) pane.id = uid("p");
    paneIds.add(pane.id);

    for (const tab of pane.tabs) {
      if (!tab.id || tabIds.has(tab.id)) tab.id = uid("t");
      tabIds.add(tab.id);
    }
    if (!pane.tabs.some((t) => t.id === pane.activeTabId)) {
      pane.activeTabId = pane.tabs[0]?.id ?? null;
    }
  }
  return panes;
};
