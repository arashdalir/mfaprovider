import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import type { EntryView } from "@/ipc/client";
import { goBack } from "@/lib/back-stack";
import { IN_STEP, fakeApi } from "@/test/fake-api";

import { OpenVault } from "./OpenVault";

const entry: EntryView = {
  id: "1",
  otp_type: "totp",
  issuer: "GitHub",
  account: "alice",
  icon: null,
  tags: [],
  notes: "",
  folder_id: null,
  params: {},
  created_at_ms: 0,
  updated_at_ms: 0,
  code: { state: "ready", text: "482913", period_seconds: 30, seconds_remaining: 12 },
};

function open(onLock = vi.fn(), overrides: Partial<VaultApi> = {}) {
  const api = fakeApi({
    listEntries: vi.fn().mockResolvedValue([entry]),
    listOtpTypes: vi.fn().mockResolvedValue([{ id: "totp", params: [] }]),
    ...overrides,
  });
  render(
    <ApiContext.Provider value={api}>
      <OpenVault onLock={onLock} theme="system" onThemeChange={vi.fn()} />
    </ApiContext.Provider>,
  );
  return { api, onLock };
}

/** The features live in the side menu: open it and pick one. */
async function chooseFromMenu(name: string) {
  await userEvent.click(await screen.findByRole("button", { name: "Menu" }));
  const menu = await screen.findByRole("navigation", { name: "Menu" });
  await userEvent.click(within(menu).getByRole("button", { name }));
}

describe("the sync icon", () => {
  const status = (auto: Partial<typeof IN_STEP>) => ({
    syncStatus: vi.fn().mockResolvedValue({
      enabled: true,
      location: "C:/f",
      targets: [{ id: "t", name: "Sync", location: "C:/f", is_default: true }],
      auto: { ...IN_STEP, ...auto },
    }),
  });

  it("is green, with the time, while everything is synced", async () => {
    open(vi.fn(), status({ last_good_ms: 1_700_000_000_000 }));
    const icon = await screen.findByRole("button", { name: /^Synced: Last synced at/ });
    expect(icon.querySelector("svg")).toHaveClass("text-green-600");
  });

  it("is not there when sync is off", async () => {
    open();
    await screen.findByText(/GitHub/);
    expect(screen.queryByRole("button", { name: /^Sync(ed| needs attention):/ })).toBeNull();
  });

  it("shows why and opens the Sync screen when changes are not synced yet", async () => {
    open(vi.fn(), status({ in_step: false, needs_attention: true }));
    const icon = await screen.findByRole("button", { name: /Changes on this device are not synced yet/ });
    await userEvent.click(icon);
    expect(await screen.findByRole("region", { name: "Sync" })).toBeInTheDocument();
  });

  it("shows an error, with what went wrong, even when automatic sync is on", async () => {
    open(
      vi.fn(),
      status({
        in_step: false,
        needs_attention: true,
        problem: { code: "sync_file_missing", since_ms: 1_700_000_000_000 },
      }),
    );
    const icon = await screen.findByRole("button", { name: /Sync has not worked since/ });
    expect(icon).toHaveAccessibleName(/not where it was expected/);
    expect(icon.querySelector("svg")).toHaveClass("text-destructive");
  });

  it("shows a warning that has not been read, although the device is in step", async () => {
    open(vi.fn(), status({ older_than_seen: true, needs_attention: true }));
    const icon = await screen.findByRole("button", { name: /sync warning has not been read/ });
    expect(icon.querySelector("svg")).toHaveClass("text-amber-600");
  });

  it("shows when automatic sync is off", async () => {
    open(vi.fn(), status({ enabled: false, needs_attention: true }));
    expect(
      await screen.findByRole("button", { name: /Automatic sync is off on this device/ }),
    ).toBeInTheDocument();
  });
});

describe("OpenVault", () => {
  it("shows the list with add and lock buttons", async () => {
    const { onLock } = open();
    expect(await screen.findByText(/GitHub/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Lock" }));
    expect(onLock).toHaveBeenCalled();
  });

  it("opens the add chooser and returns to the list on cancel", async () => {
    open();
    await userEvent.click(await screen.findByRole("button", { name: "Add account" }));
    expect(await screen.findByRole("region", { name: "Add account" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(await screen.findByText(/GitHub/)).toBeInTheDocument();
  });

  it("opens the edit form for the chosen account and returns after saving", async () => {
    const { api } = open();
    await userEvent.click(await screen.findByRole("button", { name: "Edit GitHub · alice" }));
    expect(await screen.findByLabelText("Issuer")).toHaveValue("GitHub");
    await userEvent.type(screen.getByLabelText("Account"), "!");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(api.editEntry).toHaveBeenCalledWith("1", expect.objectContaining({ account: "alice!" }));
    expect(await screen.findByRole("button", { name: "Add account" })).toBeInTheDocument();
  });
});

describe("OpenVault settings", () => {
  it("tells the core the remembered idle time once unlocked", async () => {
    window.localStorage.setItem(
      "mfa-settings",
      JSON.stringify({ idleLockMinutes: 15, clipboardClearSeconds: 30 }),
    );
    const { api } = open();
    await screen.findByText(/GitHub/);
    expect(api.setIdleLock).toHaveBeenCalledWith(900);
    window.localStorage.clear();
  });

  it("opens and closes the settings screen", async () => {
    open();
    await chooseFromMenu("Settings");
    expect(screen.getByRole("region", { name: "Settings" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Done" }));
    expect(await screen.findByText(/GitHub/)).toBeInTheDocument();
  });
});

describe("OpenVault back navigation", () => {
  const systemBack = async () => {
    window.history.back();
    await new Promise((resolve) => setTimeout(resolve, 20));
  };

  it("goes back one level at a time inside Add account, with the button or the system back", async () => {
    open();
    await userEvent.click(await screen.findByRole("button", { name: "Add account" }));
    await userEvent.click(screen.getByRole("button", { name: "Paste an otpauth:// link" }));
    expect(screen.getByRole("heading", { name: /link/i })).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(await screen.findByRole("region", { name: "Add account" })).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Paste an otpauth:// link" }));
    await act(systemBack);
    expect(await screen.findByRole("region", { name: "Add account" })).toBeInTheDocument();

    await act(systemBack);
    expect(await screen.findByText(/GitHub/)).toBeInTheDocument();
  });

  it("leaves Settings with the system back", async () => {
    open();
    await chooseFromMenu("Settings");
    await act(systemBack);
    expect(await screen.findByText(/GitHub/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Back" })).not.toBeInTheDocument();
  });

  it("has no Back button on the account list", async () => {
    open();
    await screen.findByText(/GitHub/);
    expect(screen.queryByRole("button", { name: "Back" })).not.toBeInTheDocument();
  });
});

describe("OpenVault sync", () => {
  it("opens the sync screen and leaves it with Back", async () => {
    open();
    await chooseFromMenu("Sync");
    expect(await screen.findByRole("region", { name: "Sync" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(await screen.findByText(/GitHub/)).toBeInTheDocument();
  });
});

describe("OpenVault import", () => {
  it("opens the import screen and returns to the list", async () => {
    open();
    await chooseFromMenu("Import");
    expect(await screen.findByRole("region", { name: "Import" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(await screen.findByText(/GitHub/)).toBeInTheDocument();
  });
});

describe("OpenVault side menu", () => {
  it("keeps Lock at the top of the app, outside the menu", async () => {
    open();
    await screen.findByText(/GitHub/);
    await userEvent.click(screen.getByRole("button", { name: "Menu" }));
    const menu = await screen.findByRole("navigation", { name: "Menu" });
    expect(within(menu).queryByRole("button", { name: "Lock" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Lock" })).toBeInTheDocument();
  });

  it("lists the features", async () => {
    open();
    await userEvent.click(await screen.findByRole("button", { name: "Menu" }));
    const menu = await screen.findByRole("navigation", { name: "Menu" });
    const names = within(menu).getAllByRole("button").map((button) => button.textContent);
    expect(names).toEqual(["Import", "Sync", "Settings", "About"]);
  });

  it("closes with Escape, the back button and a tap outside", async () => {
    open();
    for (const close of [
      () => userEvent.keyboard("{Escape}"),
      () => userEvent.click(screen.getByRole("button", { name: "Close menu" })),
      () => act(() => goBack()),
    ]) {
      await userEvent.click(await screen.findByRole("button", { name: "Menu" }));
      await screen.findByRole("navigation", { name: "Menu" });
      await close();
      await waitFor(() =>
        expect(screen.queryByRole("navigation", { name: "Menu" })).not.toBeInTheDocument(),
      );
    }
  });

  it("opens About, with the version and a link that expects the browser to cover the app", async () => {
    const { api } = open();
    await chooseFromMenu("About");
    expect(await screen.findByText("1.2.3")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Project on GitHub" }));

    expect(api.expectSystemScreen).toHaveBeenCalled();
    expect(api.openProjectPage).toHaveBeenCalled();
  });
});

describe("editing from inside a folder", () => {
  it("returns to that folder", async () => {
    open(vi.fn(), {
      listEntries: vi.fn().mockResolvedValue([{ ...entry, folder_id: "f1" }]),
      listFolders: vi.fn().mockResolvedValue([
        { id: "f1", name: "Work", color: "blue", icon: "briefcase", account_count: 1, sync_target: null },
      ]),
    });
    await userEvent.click(await screen.findByRole("button", { name: "Open folder Work" }));
    await userEvent.click(await screen.findByRole("button", { name: "Edit folder Work" }));
    await userEvent.click(await screen.findByRole("button", { name: "Cancel" }));

    expect(await screen.findByRole("heading", { name: "Work" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Back to all accounts" })).toBeInTheDocument();
  });
});
