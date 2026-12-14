import test from "node:test";
import assert from "node:assert/strict";
import { uid, claimUniqueIds } from "./ids.js";

test("uid generated in a tight loop never repeats", () => {
  const ids = new Set(Array.from({ length: 20000 }, () => uid("t")));
  assert.equal(ids.size, 20000);
});

test("new ids cannot collide with ids restored from a previous session", () => {
  // Old sequential ids kept in localStorage; new ids are random, so no overlap.
  const restored = ["t1", "t2", "t3", "p1", "p2"];
  for (let i = 0; i < 5000; i++) {
    assert.ok(!restored.includes(uid("t")));
  }
});

test("claimUniqueIds dedupes panes/tabs and fixes activeTabId", () => {
  const panes = [
    { id: "p1", activeTabId: "t1", tabs: [{ id: "t1" }, { id: "t2" }] },
    // duplicated pane id + duplicated tab id + dangling activeTabId
    { id: "p1", activeTabId: "gone", tabs: [{ id: "t2" }, { id: "t3" }] },
  ];
  claimUniqueIds(panes);

  assert.equal(new Set(panes.map((p) => p.id)).size, 2);
  const tabIds = panes.flatMap((p) => p.tabs.map((t) => t.id));
  assert.equal(new Set(tabIds).size, tabIds.length);
  assert.equal(panes[1].activeTabId, panes[1].tabs[0].id);
});

test("claimUniqueIds keeps valid restored ids untouched", () => {
  const pane = { id: "p1", activeTabId: "t2", tabs: [{ id: "t1" }, { id: "t2" }] };
  claimUniqueIds([pane]);
  assert.equal(pane.id, "p1");
  assert.deepEqual(
    pane.tabs.map((t) => t.id),
    ["t1", "t2"],
  );
  assert.equal(pane.activeTabId, "t2");
});
