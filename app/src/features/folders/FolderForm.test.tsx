import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import { IpcCallError } from "@/ipc/client";
import type { FolderView } from "@/ipc/generated/FolderView";
import { IN_STEP, fakeApi } from "@/test/fake-api";

import { FolderForm } from "./FolderForm";

const work: FolderView = {
  id: "f1",
  name: "Work",
  color: "blue",
  icon: "briefcase",
  account_count: 3,
  sync_target: null,
};

const PRIVATE = { id: "p", name: "Private", location: "C:/cloud/p.mfasync", is_default: true };
const EMPLOYER = { id: "w", name: "Employer", location: "//work/w.mfasync", is_default: false };
const TWO_TARGETS = {
  syncStatus: vi.fn().mockResolvedValue({
    enabled: true,
    location: PRIVATE.location,
    auto: IN_STEP,
    targets: [PRIVATE, EMPLOYER],
  }),
};

function open(folder: FolderView | null, overrides: Partial<VaultApi> = {}) {
  const api = fakeApi(overrides);
  const onDone = vi.fn();
  const onCancel = vi.fn();
  render(
    <ApiContext.Provider value={api}>
      <FolderForm folder={folder} onDone={onDone} onCancel={onCancel} />
    </ApiContext.Provider>,
  );
  return { api, onDone, onCancel, user: userEvent.setup() };
}

describe("making a folder", () => {
  it("sends the name, the chosen colour and the chosen icon", async () => {
    const { api, onDone, user } = open(null);

    await user.type(screen.getByLabelText("Folder name"), "Banks");
    await user.click(screen.getByRole("radio", { name: "Colour green" }));
    await user.click(screen.getByRole("radio", { name: "Icon bank" }));
    await user.click(screen.getByRole("button", { name: "Make folder" }));

    expect(api.addFolder).toHaveBeenCalledWith({ name: "Banks", color: "green", icon: "bank" });
    expect(onDone).toHaveBeenCalled();
  });

  it("starts with a default colour and icon", async () => {
    const { api, user } = open(null);
    await user.type(screen.getByLabelText("Folder name"), "A");
    await user.click(screen.getByRole("button", { name: "Make folder" }));
    expect(api.addFolder).toHaveBeenCalledWith({ name: "A", color: "blue", icon: "folder" });
  });

  it("does not call the core without a name", async () => {
    const { api, user } = open(null);
    await user.click(screen.getByRole("button", { name: "Make folder" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Give the folder a name.");
    expect(api.addFolder).not.toHaveBeenCalled();
  });

  it("shows why the core refused and stays open", async () => {
    const refusal = new IpcCallError({ code: "invalid_input", message: "a folder name is too long" });
    const { onDone, user } = open(null, { addFolder: vi.fn().mockRejectedValue(refusal) });
    await user.type(screen.getByLabelText("Folder name"), "A");
    await user.click(screen.getByRole("button", { name: "Make folder" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("too long");
    expect(onDone).not.toHaveBeenCalled();
  });
});

describe("changing a folder", () => {
  it("starts with what the folder has and saves the changes", async () => {
    const { api, user } = open(work);
    expect(screen.getByLabelText("Folder name")).toHaveValue("Work");
    expect(screen.getByRole("radio", { name: "Colour blue" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "Icon briefcase" })).toBeChecked();

    await user.clear(screen.getByLabelText("Folder name"));
    await user.type(screen.getByLabelText("Folder name"), "Job");
    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(api.editFolder).toHaveBeenCalledWith("f1", { name: "Job", color: "blue", icon: "briefcase" });
  });

  it("asks before deleting and says the accounts are kept", async () => {
    const { api, onDone, user } = open(work);

    await user.click(screen.getByRole("button", { name: "Delete…" }));

    expect(screen.getByRole("alertdialog")).toHaveTextContent(/3 accounts are kept/);
    expect(api.deleteFolder).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Delete folder" }));
    expect(api.deleteFolder).toHaveBeenCalledWith("f1");
    expect(onDone).toHaveBeenCalled();
  });

  it("keeps the folder when deleting is called off", async () => {
    const { api, user } = open(work);
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Keep it" }));
    expect(api.deleteFolder).not.toHaveBeenCalled();
    expect(screen.getByLabelText("Folder name")).toBeInTheDocument();
  });

  it("cancels without calling the core", async () => {
    const { api, onCancel, user } = open(work);
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancel).toHaveBeenCalled();
    expect(api.editFolder).not.toHaveBeenCalled();
  });
});

describe("choosing where a folder is kept", () => {
  it("offers nothing while sync is off", async () => {
    open(null);
    await screen.findByLabelText("Folder name");
    expect(screen.queryByLabelText("Keep in")).not.toBeInTheDocument();
  });

  it("offers this device only and every target, the default first", async () => {
    open(null, TWO_TARGETS);
    const choice = await screen.findByLabelText("Keep in");
    const names = Array.from(choice.querySelectorAll("option")).map((option) => option.textContent);
    expect(names).toEqual(["Private (default)", "Employer", "This device only"]);
    expect(choice).toHaveValue("p");
  });

  it("leaves a new folder with the default unless another place is chosen", async () => {
    const { api, user } = open(null, TWO_TARGETS);
    await user.type(await screen.findByLabelText("Folder name"), "A");
    await user.click(screen.getByRole("button", { name: "Make folder" }));
    expect(api.placeFolder).not.toHaveBeenCalled();
  });

  it("places a new folder in the chosen target once it exists", async () => {
    const { api, onDone, user } = open(null, TWO_TARGETS);
    await user.type(await screen.findByLabelText("Folder name"), "Gov");
    await user.selectOptions(screen.getByLabelText("Keep in"), "w");
    await user.click(screen.getByRole("button", { name: "Make folder" }));
    expect(api.placeFolder).toHaveBeenCalledWith("new-folder", "w");
    expect(onDone).toHaveBeenCalled();
  });

  it("shows where an existing folder is kept and moves it when that changes", async () => {
    const kept = { ...work, sync_target: "p" };
    const { api, user } = open(kept, TWO_TARGETS);
    expect(await screen.findByLabelText("Keep in")).toHaveValue("p");
    await user.selectOptions(screen.getByLabelText("Keep in"), "w");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(api.editFolder).toHaveBeenCalled();
    expect(api.placeFolder).toHaveBeenCalledWith("f1", "w");
  });

  it("can keep a folder on this device only", async () => {
    const kept = { ...work, sync_target: "p" };
    const { api, user } = open(kept, TWO_TARGETS);
    await user.selectOptions(await screen.findByLabelText("Keep in"), "This device only");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(api.placeFolder).toHaveBeenCalledWith("f1", null);
  });

  it("does not move a folder that stays where it is", async () => {
    const kept = { ...work, sync_target: "w" };
    const { api, user } = open(kept, TWO_TARGETS);
    expect(await screen.findByLabelText("Keep in")).toHaveValue("w");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(api.placeFolder).not.toHaveBeenCalled();
  });
});
