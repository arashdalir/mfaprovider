import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import { IpcCallError, type IpcErrorCode } from "@/ipc/client";
import { goBack } from "@/lib/back-stack";
import { fakeApi } from "@/test/fake-api";

import { SECRET_VISIBLE_MS } from "./ShowSyncSecret";
import { SyncScreen } from "./SyncScreen";

const FILE = "C:\\Cloud\\mfa-provider.mfasync";
const PASSPHRASE = "a long sync passphrase";
const SECRET = "ABCD-EFGH-IJKL-MNOP-QRST-UVWX-YZ23";
const ON = { enabled: true, location: FILE };

const refusal = (code: IpcErrorCode, message: string | null = null) =>
  new IpcCallError({ code, message });

const outcome = (over: object = {}) => ({
  wrote: false,
  local_changed: false,
  older_than_seen: false,
  old_password_returned: false,
  ...over,
});

type User = ReturnType<typeof userEvent.setup>;

function open(overrides: Partial<VaultApi> = {}) {
  const api = fakeApi({
    chooseSyncFile: vi.fn().mockResolvedValue(FILE),
    syncBeginTurnOn: vi.fn().mockResolvedValue({ sync_secret_text: SECRET, qr_svg: "<svg/>" }),
    ...overrides,
  });
  const user = userEvent.setup();
  const view = render(
    <ApiContext.Provider value={api}>
      <SyncScreen onClose={vi.fn()} />
    </ApiContext.Provider>,
  );
  return { api, user, ...view };
}

const click = async (user: User, name: string | RegExp) =>
  user.click(await screen.findByRole("button", { name }));

afterEach(() => {
  vi.useRealTimers();
});

describe("turning sync on", () => {
  async function toPassword(overrides: Partial<VaultApi> = {}) {
    const opened = open(overrides);
    await click(opened.user, "Turn on sync…");
    await click(opened.user, "Choose where to keep the file…");
    return opened;
  }

  async function choosePassword(user: User, password: string, repeat = password) {
    await user.type(await screen.findByLabelText("Sync password"), password);
    await user.type(screen.getByLabelText("Repeat sync password"), repeat);
    await click(user, "Continue");
  }

  it("chooses a new file, then asks for a password under its own name", async () => {
    const { api } = await toPassword();

    const box = await screen.findByLabelText<HTMLInputElement>("Sync password");

    expect(api.chooseSyncFile).toHaveBeenCalledWith("create");
    expect(screen.getByText(FILE)).toBeInTheDocument();
    expect(box.form?.querySelector('input[autocomplete="username"]')).toHaveValue(
      "mfa-provider sync password",
    );
  });

  it("stays where it was when the dialog is cancelled", async () => {
    await toPassword({ chooseSyncFile: vi.fn().mockResolvedValue(null) });

    expect(screen.getByRole("button", { name: "Choose where to keep the file…" })).toBeEnabled();
    expect(screen.queryByLabelText("Sync password")).not.toBeInTheDocument();
  });

  it.each([
    ["too short", "too short", /at least 12/],
    [PASSPHRASE, "another long passphrase", /do not match/],
  ])("does not call the core for %s / %s", async (password, repeat, problem) => {
    const { api, user } = await toPassword();

    await choosePassword(user, password, repeat);

    expect(screen.getByRole("alert")).toHaveTextContent(problem);
    expect(api.syncBeginTurnOn).not.toHaveBeenCalled();
  });

  it("shows the recovery sheet and turns sync on only once it is saved", async () => {
    const syncStatus = vi.fn().mockResolvedValue({ enabled: false, location: null });
    const syncFinishTurnOn = vi.fn(async () => {
      syncStatus.mockResolvedValue(ON);
    });
    const { api, user } = await toPassword({ syncStatus, syncFinishTurnOn });

    await choosePassword(user, PASSPHRASE);

    expect(await screen.findByLabelText("Sync secret")).toHaveTextContent(SECRET);
    expect(screen.getByRole("img", { name: "QR code of the sync secret" })).toBeInTheDocument();
    expect(api.syncBeginTurnOn).toHaveBeenCalledWith(PASSPHRASE);
    const finish = screen.getByRole("button", { name: "Turn on sync" });
    expect(finish).toBeDisabled();

    await user.click(screen.getByLabelText("I have saved the sync secret"));
    await user.click(finish);

    expect(await screen.findByRole("button", { name: "Sync now" })).toBeInTheDocument();
    expect(screen.queryByText(SECRET)).not.toBeInTheDocument();
  });

  it("warns that locking now makes the shown secret useless", async () => {
    const { user } = await toPassword();

    await choosePassword(user, PASSPHRASE);

    expect(await screen.findByText(/locks before you turn sync on/)).toHaveTextContent(
      /new secret/,
    );
  });

  it("keeps the sheet when the file cannot be created", async () => {
    const { user } = await toPassword({
      syncFinishTurnOn: vi.fn().mockRejectedValue(refusal("sync_file_exists")),
    });
    await choosePassword(user, PASSPHRASE);

    await user.click(await screen.findByLabelText("I have saved the sync secret"));
    await click(user, "Turn on sync");

    expect(await screen.findByRole("alert")).toHaveTextContent("already a file there");
    expect(screen.getByLabelText("Sync secret")).toBeInTheDocument();
  });

  it("says why the core refused the password", async () => {
    const { user } = await toPassword({
      syncBeginTurnOn: vi.fn().mockRejectedValue(refusal("weak_password")),
    });

    await choosePassword(user, PASSPHRASE);

    expect(await screen.findByRole("alert")).toHaveTextContent("at least Fair");
  });

  it("drops what is pending when cancelled", async () => {
    const { api, user } = await toPassword();
    await choosePassword(user, PASSPHRASE);

    await click(user, "Cancel");

    expect(api.syncCancel).toHaveBeenCalled();
    expect(await screen.findByRole("button", { name: "Turn on sync…" })).toBeInTheDocument();
  });

  it("goes back to the start of sync, not out of it, on system back", async () => {
    const { api } = await toPassword();
    await screen.findByLabelText("Sync password");

    act(() => void goBack());

    expect(await screen.findByRole("button", { name: "Turn on sync…" })).toBeInTheDocument();
    expect(api.syncCancel).toHaveBeenCalled();
  });

  it("drops what is pending when the screen goes away", async () => {
    const { api, user, unmount } = await toPassword();
    await choosePassword(user, PASSPHRASE);
    await screen.findByLabelText("Sync secret");

    unmount();

    expect(api.syncCancel).toHaveBeenCalled();
  });
});

describe("joining", () => {
  async function toSecret(overrides: Partial<VaultApi> = {}) {
    const opened = open(overrides);
    await click(opened.user, "Join a sync file…");
    await click(opened.user, "Choose the sync file…");
    return opened;
  }

  async function enter(user: User) {
    await user.type(await screen.findByLabelText("Sync secret"), SECRET);
    await click(user, "Continue");
    await user.type(await screen.findByLabelText("Sync password"), PASSPHRASE);
    await click(user, "Open the file");
  }

  it("asks for the secret and the password in separate forms, each named", async () => {
    const { api, user } = await toSecret();

    const secretBox = await screen.findByLabelText<HTMLInputElement>("Sync secret");
    expect(api.chooseSyncFile).toHaveBeenCalledWith("open");
    expect(secretBox).toHaveAttribute("type", "password");
    expect(secretBox.form?.querySelector('input[autocomplete="username"]')).toHaveValue(
      "mfa-provider sync secret",
    );
    expect(screen.queryByLabelText("Sync password")).not.toBeInTheDocument();

    await user.type(secretBox, SECRET);
    await click(user, "Continue");

    expect(await screen.findByLabelText("Sync password")).toBeInTheDocument();
    expect(screen.queryByLabelText("Sync secret")).not.toBeInTheDocument();
  });

  it("previews what joining does, then joins and runs one round", async () => {
    const calls: string[] = [];
    const syncStatus = vi.fn().mockResolvedValue({ enabled: false, location: null });
    const { api, user } = await toSecret({
      syncStatus,
      syncPreviewJoin: vi.fn().mockResolvedValue({ added: 2, duplicates: 1, removed: 0 }),
      syncFinishJoin: vi.fn(async () => {
        calls.push("join");
        syncStatus.mockResolvedValue(ON);
      }),
      syncNow: vi.fn(async () => {
        calls.push("sync");
        return outcome({ wrote: true });
      }),
    });

    await enter(user);

    expect(await screen.findByText("Accounts added to this device: 2")).toBeInTheDocument();
    expect(screen.getByText("Already here and not doubled: 1")).toBeInTheDocument();
    expect(screen.queryByText(/deleted on another device/)).not.toBeInTheDocument();
    expect(api.syncPreviewJoin).toHaveBeenCalledWith(SECRET, PASSPHRASE);
    expect(calls).toEqual([]);

    await click(user, "Join");

    expect(await screen.findByRole("button", { name: "Sync now" })).toBeInTheDocument();
    expect(calls).toEqual(["join", "sync"]);
  });

  it("warns about accounts that joining deletes here", async () => {
    const { user } = await toSecret({
      syncPreviewJoin: vi.fn().mockResolvedValue({ added: 0, duplicates: 0, removed: 3 }),
    });

    await enter(user);

    expect(
      await screen.findByText("Removed here because they were deleted on another device: 3"),
    ).toBeInTheDocument();
  });

  it("lets the secret be typed again after a refusal", async () => {
    const { user } = await toSecret({
      syncPreviewJoin: vi.fn().mockRejectedValue(refusal("sync_cannot_open")),
    });

    await enter(user);

    expect(await screen.findByRole("alert")).toHaveTextContent(/password or sync secret is wrong/);
    await click(user, "Change the sync secret");
    expect(await screen.findByLabelText("Sync secret")).toHaveValue("");
  });
});

describe("sync turned on", () => {
  const on = (overrides: Partial<VaultApi> = {}) =>
    open({ syncStatus: vi.fn().mockResolvedValue(ON), ...overrides });

  it("shows where the file is and that sync does not run by itself", async () => {
    on();

    expect(await screen.findByText(FILE)).toBeInTheDocument();
    expect(screen.getByText(/does not run by itself yet/)).toBeInTheDocument();
  });

  it.each([
    [outcome(), "Already up to date."],
    [outcome({ local_changed: true }), "Changes from the file are now on this device."],
    [outcome({ wrote: true }), "This device's changes are now in the file."],
    [
      outcome({ wrote: true, local_changed: true }),
      "Changes were combined, here and in the file.",
    ],
  ])("says what a round did (%o)", async (result, message) => {
    const { user } = on({ syncNow: vi.fn().mockResolvedValue(result) });

    await click(user, "Sync now");

    expect(await screen.findByText(message)).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it.each([
    ["older_than_seen", /older than one this device has seen/],
    ["old_password_returned", /old sync password opens the file again/],
  ])("warns about %s", async (flag, warning) => {
    const { user } = on({ syncNow: vi.fn().mockResolvedValue(outcome({ [flag]: true })) });

    await click(user, "Sync now");

    expect(await screen.findByRole("alert")).toHaveTextContent(warning);
  });

  it("reports a round that failed", async () => {
    const { user } = on({
      syncNow: vi.fn().mockRejectedValue(refusal("sync_file_missing")),
    });

    await click(user, "Sync now");

    expect(await screen.findByRole("alert")).toHaveTextContent("not where it was expected");
  });

  it("shows the sync secret for the device password and hides it again", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const syncRevealSecret = vi
      .fn()
      .mockResolvedValue({ sync_secret_text: SECRET, qr_svg: null });
    const opened = open({ syncStatus: vi.fn().mockResolvedValue(ON), syncRevealSecret });
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });

    await click(user, "Show sync secret…");
    expect(opened.api.syncRevealSecret).not.toHaveBeenCalled();
    await user.type(screen.getByLabelText("Device password"), "device pw{enter}");

    expect(await screen.findByLabelText("Sync secret")).toHaveTextContent(SECRET);
    expect(syncRevealSecret).toHaveBeenCalledWith("device pw");
    act(() => void vi.advanceTimersByTime(SECRET_VISIBLE_MS));
    expect(screen.queryByText(SECRET)).not.toBeInTheDocument();
  });

  it("turns sync off only with the device password, saying what stays", async () => {
    const syncStatus = vi.fn().mockResolvedValue(ON);
    const syncTurnOff = vi.fn(async () => {
      syncStatus.mockResolvedValue({ enabled: false, location: null });
    });
    const { user } = open({ syncStatus, syncTurnOff });

    await click(user, "Turn off sync…");
    expect(screen.getByText(/accounts stay on this device/)).toBeInTheDocument();
    expect(screen.getByText(/file is not deleted/)).toBeInTheDocument();
    await user.type(screen.getByLabelText("Device password"), "device pw");
    await click(user, "Turn off");

    expect(await screen.findByRole("button", { name: "Turn on sync…" })).toBeInTheDocument();
    expect(syncTurnOff).toHaveBeenCalledWith("device pw");
  });

  it("clears a wrong device password and stays on", async () => {
    const { user } = on({ syncTurnOff: vi.fn().mockRejectedValue(refusal("wrong_password")) });

    await click(user, "Turn off sync…");
    await user.type(screen.getByLabelText("Device password"), "nope{enter}");

    expect(await screen.findByRole("alert")).toHaveTextContent("Wrong password.");
    expect(screen.getByLabelText("Device password")).toHaveValue("");
  });
});

describe("the sync screen", () => {
  it("says so when the status cannot be read", async () => {
    open({ syncStatus: vi.fn().mockRejectedValue(refusal("storage_failed")) });

    expect(await screen.findByRole("alert")).toHaveTextContent("could not be read or written");
  });
});
