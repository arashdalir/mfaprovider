import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { ApiContext } from "@/ipc/api-context";
import { fakeApi } from "@/test/fake-api";

import { PullToSync } from "./PullToSync";

function open(enabled = true, overrides = {}) {
  const api = fakeApi(overrides);
  render(
    <ApiContext.Provider value={api}>
      <PullToSync enabled={enabled} />
      <button type="button" className="touch-none">
        handle
      </button>
      <p>list</p>
    </ApiContext.Provider>,
  );
  return api;
}

function pull(distance: number, on = screen.getByText("list")) {
  fireEvent.touchStart(on, { touches: [{ clientY: 100 }] });
  fireEvent.touchMove(on, { touches: [{ clientY: 100 + distance }] });
  fireEvent.touchEnd(on, { touches: [] });
}

describe("pulling down to sync", () => {
  it("syncs after a long enough pull and says it worked", async () => {
    const api = open();
    pull(120);
    expect(await screen.findByText("Synced.")).toHaveClass("font-bold", "text-green-600");
    expect(api.syncNow).toHaveBeenCalledOnce();
  });

  it("says what releasing will do while the finger is down", () => {
    open();
    const list = screen.getByText("list");
    fireEvent.touchStart(list, { touches: [{ clientY: 100 }] });
    fireEvent.touchMove(list, { touches: [{ clientY: 140 }] });
    expect(screen.getByText("Pull down to sync")).toBeInTheDocument();
    fireEvent.touchMove(list, { touches: [{ clientY: 220 }] });
    expect(screen.getByText("Release to sync")).toBeInTheDocument();
  });

  it("ignores a short pull, a drag by a handle, and a pull with sync off", () => {
    const api = open();
    pull(40);
    pull(120, screen.getByRole("button", { name: "handle" }));
    expect(api.syncNow).not.toHaveBeenCalled();
  });

  it("does nothing when sync is off", () => {
    const api = open(false);
    pull(120);
    expect(api.syncNow).not.toHaveBeenCalled();
  });

  it("names what could not be synced", async () => {
    open(true, {
      syncNow: vi.fn().mockResolvedValue({ failed: [{ target: "w", name: "Work" }] }),
    });
    pull(120);
    expect(await screen.findByText("Could not sync: Work.")).toHaveClass("text-destructive");
  });

  it("is amber when the round worked but has a warning", async () => {
    open(true, {
      syncNow: vi.fn().mockResolvedValue({ failed: [], older_than_seen: true }),
    });
    pull(120);
    expect(await screen.findByText(/with a warning/)).toHaveClass("text-amber-600");
  });
});
