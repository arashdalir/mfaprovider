import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { ApiContext } from "@/ipc/api-context";
import type { EntryView } from "@/ipc/client";
import type { FolderView } from "@/ipc/generated/FolderView";
import { fakeApi } from "@/test/fake-api";

import { MergeFolder } from "./MergeFolder";
import { foldersSharingAName } from "./same-name";

const folder = (id: string, name: string): FolderView => ({
  id,
  name,
  color: "blue",
  icon: "briefcase",
  account_count: 1,
  sync_target: null,
});

const entry = (id: string, issuer: string, notes: string): EntryView => ({
  id,
  otp_type: "totp",
  issuer,
  account: "me",
  icon: null,
  tags: [],
  notes,
  folder_id: null,
  params: {},
  created_at_ms: 0,
  updated_at_ms: 0,
  code: { state: "ready", text: "482913", period_seconds: 30, seconds_remaining: 12 },
});

function open() {
  const api = fakeApi({
    listFolders: vi
      .fn()
      .mockResolvedValue([folder("games", "Games"), folder("a", "Work"), folder("b", "work ")]),
    listEntries: vi
      .fn()
      .mockResolvedValue([entry("1", "Old", "first"), entry("2", "New", "second")]),
    previewFolderMerge: vi
      .fn()
      .mockResolvedValue({ accounts_moved: 2, identical: [], similar: [["1", "2"]] }),
  });
  const onDone = vi.fn();
  render(
    <ApiContext.Provider value={api}>
      <MergeFolder folder={folder("b", "work ")} onDone={onDone} onCancel={vi.fn()} />
    </ApiContext.Provider>,
  );
  return { api, onDone, user: userEvent.setup() };
}

describe("merging folders", () => {
  it("offers the folder with the same name first and previews it", async () => {
    const { api } = open();
    expect(await screen.findByText(/2 accounts will move into Work/)).toBeInTheDocument();
    expect(api.previewFolderMerge).toHaveBeenCalledWith("b", "a");
    expect(api.mergeFolders).not.toHaveBeenCalled();
  });

  it("keeps every look-alike unless one is ticked, and never all of them", async () => {
    const { api, onDone, user } = open();
    await user.click(await screen.findByRole("checkbox", { name: "Delete New · me" }));
    expect(screen.getByRole("checkbox", { name: "Delete Old · me" })).toBeDisabled();

    await user.click(screen.getByRole("button", { name: "Merge folders" }));

    expect(api.mergeFolders).toHaveBeenCalledWith("b", "a", ["2"]);
    await waitFor(() => expect(onDone).toHaveBeenCalled());
  });
});

describe("finding folders that share a name", () => {
  it("ignores case and spaces, and finds nothing among different names", () => {
    const pair = foldersSharingAName([folder("a", "Work"), folder("b", "work ")]);
    expect([pair?.first.id, pair?.later.id]).toEqual(["a", "b"]);
    expect(foldersSharingAName([folder("a", "Work"), folder("g", "Games")])).toBeNull();
  });
});
