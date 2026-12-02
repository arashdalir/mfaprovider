import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import { IpcCallError } from "@/ipc/client";
import { fakeApi } from "@/test/fake-api";

import { CreateVaultScreen } from "./CreateVaultScreen";
import { SessionGate } from "./SessionGate";
import { UnlockScreen } from "./UnlockScreen";

function withApi(api: VaultApi, ui: React.ReactNode) {
  return <ApiContext.Provider value={api}>{ui}</ApiContext.Provider>;
}

afterEach(() => {
  vi.useRealTimers();
});

describe("CreateVaultScreen", () => {
  it("does not call the core while the passwords are unacceptable", async () => {
    const api = fakeApi();
    render(withApi(api, <CreateVaultScreen onCreated={vi.fn()} />));
    await userEvent.type(screen.getByLabelText("Device password"), "short");
    await userEvent.click(screen.getByRole("button", { name: "Create vault" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/at least 8/);
    expect(api.createVault).not.toHaveBeenCalled();
  });

  it("rates the password being chosen, not its repeat", async () => {
    const ratePassword = vi.fn().mockResolvedValue({ score: 1, warning: null });
    render(withApi(fakeApi({ ratePassword }), <CreateVaultScreen onCreated={vi.fn()} />));
    await userEvent.type(screen.getByLabelText("Device password"), "abc");
    await userEvent.type(screen.getByLabelText("Repeat device password"), "abd");
    expect(await screen.findByText("Strength: Weak")).toBeInTheDocument();
    expect(ratePassword).not.toHaveBeenCalledWith("abd");
  });

  it("flags a mismatching repeat", async () => {
    const api = fakeApi();
    render(withApi(api, <CreateVaultScreen onCreated={vi.fn()} />));
    await userEvent.type(screen.getByLabelText("Device password"), "long enough");
    await userEvent.type(screen.getByLabelText("Repeat device password"), "long enough!");
    await userEvent.click(screen.getByRole("button", { name: "Create vault" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/do not match/);
    expect(api.createVault).not.toHaveBeenCalled();
  });

  it("creates the vault and reports it", async () => {
    const api = fakeApi();
    const onCreated = vi.fn();
    render(withApi(api, <CreateVaultScreen onCreated={onCreated} />));
    await userEvent.type(screen.getByLabelText("Device password"), "long enough");
    await userEvent.type(screen.getByLabelText("Repeat device password"), "long enough");
    await userEvent.click(screen.getByRole("button", { name: "Create vault" }));
    await waitFor(() => expect(onCreated).toHaveBeenCalled());
    expect(api.createVault).toHaveBeenCalledWith("long enough");
  });

  it("shows the core's failure and stays usable", async () => {
    const api = fakeApi({
      createVault: vi.fn().mockRejectedValue(new IpcCallError({ code: "storage_failed", message: null })),
    });
    const onCreated = vi.fn();
    render(withApi(api, <CreateVaultScreen onCreated={onCreated} />));
    await userEvent.type(screen.getByLabelText("Device password"), "long enough");
    await userEvent.type(screen.getByLabelText("Repeat device password"), "long enough");
    await userEvent.click(screen.getByRole("button", { name: "Create vault" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/could not be read or written/);
    expect(onCreated).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Create vault" })).toBeEnabled();
  });
});

describe("UnlockScreen", () => {
  it("unlocks with the typed password", async () => {
    const api = fakeApi();
    const onUnlocked = vi.fn();
    render(withApi(api, <UnlockScreen onUnlocked={onUnlocked} />));
    await userEvent.type(screen.getByLabelText("Device password"), "my password{enter}");
    await waitFor(() => expect(onUnlocked).toHaveBeenCalled());
    expect(api.unlock).toHaveBeenCalledWith("my password");
  });

  it("says so on a wrong password and clears the field", async () => {
    const api = fakeApi({
      unlock: vi.fn().mockRejectedValue(new IpcCallError({ code: "wrong_password", message: null })),
    });
    render(withApi(api, <UnlockScreen onUnlocked={vi.fn()} />));
    await userEvent.type(screen.getByLabelText("Device password"), "nope{enter}");
    expect(await screen.findByRole("alert")).toHaveTextContent("Wrong password.");
    expect(screen.getByLabelText("Device password")).toHaveValue("");
  });

  const bio = (over: object) =>
    vi.fn().mockResolvedValue({ available: true, enabled: true, password_due: false, reprompt_days: 7, ...over });

  it("offers no fingerprint button when it is off", async () => {
    const api = fakeApi();
    render(withApi(api, <UnlockScreen onUnlocked={vi.fn()} />));
    await waitFor(() => expect(api.biometricStatus).toHaveBeenCalled());
    expect(screen.queryByRole("button", { name: /fingerprint/ })).not.toBeInTheDocument();
  });

  const cancelled = () => new IpcCallError({ code: "biometric_cancelled", message: null });

  it("asks for the fingerprint by itself and unlocks", async () => {
    const api = fakeApi({ biometricStatus: bio({}) });
    const onUnlocked = vi.fn();
    render(withApi(api, <UnlockScreen onUnlocked={onUnlocked} />));
    await waitFor(() => expect(onUnlocked).toHaveBeenCalled());
    expect(api.unlockWithBiometric).toHaveBeenCalledTimes(1);
  });

  it("leaves the password box and the button when the automatic prompt is cancelled", async () => {
    const api = fakeApi({
      biometricStatus: bio({}),
      unlockWithBiometric: vi
        .fn()
        .mockRejectedValueOnce(cancelled())
        .mockResolvedValue(undefined),
    });
    const onUnlocked = vi.fn();
    render(withApi(api, <UnlockScreen onUnlocked={onUnlocked} />));
    await waitFor(() => expect(api.unlockWithBiometric).toHaveBeenCalledTimes(1));
    const button = await screen.findByRole("button", { name: /fingerprint/ });
    await waitFor(() => expect(button).toBeEnabled());
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByLabelText("Device password")).toBeEnabled();

    await userEvent.click(button);
    await waitFor(() => expect(onUnlocked).toHaveBeenCalled());
  });

  it("asks once more each time the app comes back", async () => {
    const api = fakeApi({
      biometricStatus: bio({}),
      unlockWithBiometric: vi.fn().mockRejectedValue(cancelled()),
    });
    render(withApi(api, <UnlockScreen onUnlocked={vi.fn()} />));
    await waitFor(() => expect(api.unlockWithBiometric).toHaveBeenCalledTimes(1));

    const state = vi.spyOn(document, "visibilityState", "get");
    state.mockReturnValue("hidden");
    document.dispatchEvent(new Event("visibilitychange"));
    state.mockReturnValue("visible");
    document.dispatchEvent(new Event("visibilitychange"));

    await waitFor(() => expect(api.unlockWithBiometric).toHaveBeenCalledTimes(2));
    state.mockRestore();
  });

  it("does not ask by itself while the app is out of sight", async () => {
    const state = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    const api = fakeApi({ biometricStatus: bio({}) });
    render(withApi(api, <UnlockScreen onUnlocked={vi.fn()} />));
    await screen.findByRole("button", { name: /fingerprint/ });
    expect(api.unlockWithBiometric).not.toHaveBeenCalled();
    state.mockRestore();
  });

  it("asks for the password instead when it is due", async () => {
    render(withApi(fakeApi({ biometricStatus: bio({ password_due: true }) }), <UnlockScreen onUnlocked={vi.fn()} />));
    expect(await screen.findByText(/type your password once/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /fingerprint/ })).not.toBeInTheDocument();
  });

  it("does not ask by itself when the password is due", async () => {
    const api = fakeApi({ biometricStatus: bio({ password_due: true }) });
    render(withApi(api, <UnlockScreen onUnlocked={vi.fn()} />));
    expect(await screen.findByText(/type your password once/)).toBeInTheDocument();
    expect(api.unlockWithBiometric).not.toHaveBeenCalled();
  });

  it("shows why a fingerprint unlock failed and re-reads the status", async () => {
    const api = fakeApi({
      biometricStatus: bio({}),
      unlockWithBiometric: vi.fn().mockRejectedValue(new IpcCallError({ code: "biometric_invalidated", message: null })),
    });
    render(withApi(api, <UnlockScreen onUnlocked={vi.fn()} />));
    expect(await screen.findByRole("alert")).toHaveTextContent(/switched off/);
    await waitFor(() => expect(api.biometricStatus).toHaveBeenCalledTimes(2));
  });

  it("cannot be submitted empty", () => {
    render(withApi(fakeApi(), <UnlockScreen onUnlocked={vi.fn()} />));
    expect(screen.getByRole("button", { name: "Unlock" })).toBeDisabled();
  });
});

describe("SessionGate", () => {
  const open = () => <p>the vault is open</p>;

  it("offers to create a vault when none exists", async () => {
    const api = fakeApi({ vaultStatus: vi.fn().mockResolvedValue({ exists: false, unlocked: false }) });
    render(withApi(api, <SessionGate>{open}</SessionGate>));
    expect(await screen.findByRole("heading", { name: "Create your vault" })).toBeInTheDocument();
  });

  it("asks for the password when a vault exists", async () => {
    render(withApi(fakeApi(), <SessionGate>{open}</SessionGate>));
    expect(await screen.findByRole("heading", { name: "Unlock" })).toBeInTheDocument();
  });

  function hideDocument(state: DocumentVisibilityState) {
    Object.defineProperty(document, "visibilityState", { configurable: true, value: state });
    document.dispatchEvent(new Event("visibilitychange"));
  }

  it("tells the core when the app leaves the screen, and shows the unlock screen", async () => {
    const status = vi
      .fn()
      .mockResolvedValueOnce({ exists: true, unlocked: true })
      .mockResolvedValue({ exists: true, unlocked: false });
    const api = fakeApi({ vaultStatus: status });
    render(withApi(api, <SessionGate>{open}</SessionGate>));
    await screen.findByText("the vault is open");
    act(() => hideDocument("hidden"));
    expect(api.reportBackgrounded).toHaveBeenCalledTimes(1);
    expect(await screen.findByRole("heading", { name: "Unlock" })).toBeInTheDocument();
    hideDocument("visible");
  });

  it("reports coming back to the screen, without locking", async () => {
    const api = fakeApi({ vaultStatus: vi.fn().mockResolvedValue({ exists: true, unlocked: true }) });
    render(withApi(api, <SessionGate>{open}</SessionGate>));
    await screen.findByText("the vault is open");
    act(() => hideDocument("visible"));
    expect(api.reportBackgrounded).not.toHaveBeenCalled();
    expect(api.reportForegrounded).toHaveBeenCalledTimes(1);
  });

  it("shows the content once unlocked and locks on request", async () => {
    const status = vi
      .fn()
      .mockResolvedValueOnce({ exists: true, unlocked: true })
      .mockResolvedValue({ exists: true, unlocked: false });
    const api = fakeApi({ vaultStatus: status });
    render(
      withApi(
        api,
        <SessionGate>
          {({ lock }) => <button onClick={() => void lock()}>Lock now</button>}
        </SessionGate>,
      ),
    );
    await userEvent.click(await screen.findByRole("button", { name: "Lock now" }));
    expect(api.lock).toHaveBeenCalled();
    expect(await screen.findByRole("heading", { name: "Unlock" })).toBeInTheDocument();
  });

  it("returns to the unlock screen when the core locks itself", async () => {
    vi.useFakeTimers();
    const status = vi
      .fn()
      .mockResolvedValueOnce({ exists: true, unlocked: true })
      .mockResolvedValue({ exists: true, unlocked: false });
    render(withApi(fakeApi({ vaultStatus: status }), <SessionGate>{open}</SessionGate>));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(screen.getByText("the vault is open")).toBeInTheDocument();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });
    expect(screen.getByRole("heading", { name: "Unlock" })).toBeInTheDocument();
  });

  it("reports a failing start and can retry", async () => {
    const status = vi
      .fn()
      .mockRejectedValueOnce(new IpcCallError({ code: "storage_failed", message: null }))
      .mockResolvedValue({ exists: true, unlocked: false });
    render(withApi(fakeApi({ vaultStatus: status }), <SessionGate>{open}</SessionGate>));
    expect(await screen.findByRole("alert")).toHaveTextContent(/could not be read or written/);
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("heading", { name: "Unlock" })).toBeInTheDocument();
  });

  it("keeps the open vault visible through a failed status poll", async () => {
    vi.useFakeTimers();
    const status = vi
      .fn()
      .mockResolvedValueOnce({ exists: true, unlocked: true })
      .mockRejectedValue(new Error("transient"));
    render(withApi(fakeApi({ vaultStatus: status }), <SessionGate>{open}</SessionGate>));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2500);
    });
    expect(screen.getByText("the vault is open")).toBeInTheDocument();
  });
});
