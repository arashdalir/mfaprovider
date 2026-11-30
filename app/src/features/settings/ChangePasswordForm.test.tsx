import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import { IpcCallError } from "@/ipc/client";
import { fakeApi } from "@/test/fake-api";

import { ChangeDevicePassword } from "./ChangePasswordForm";

const CURRENT = "Current device password";
const NEW = "New device password";
const REPEAT = "Repeat new device password";

async function open(overrides: Partial<VaultApi> = {}) {
  const api = fakeApi(overrides);
  const user = userEvent.setup();
  render(
    <ApiContext.Provider value={api}>
      <ChangeDevicePassword />
    </ApiContext.Provider>,
  );
  await user.click(screen.getByRole("button", { name: "Change device password…" }));
  return { api, user };
}

async function fill(
  user: ReturnType<typeof userEvent.setup>,
  current: string,
  next: string,
  repeat = next,
) {
  await user.type(screen.getByLabelText(CURRENT), current);
  await user.type(screen.getByLabelText(NEW), next);
  await user.type(screen.getByLabelText(REPEAT), repeat);
  await user.click(screen.getByRole("button", { name: "Change password" }));
}

describe("ChangeDevicePassword", () => {
  it("changes the password, closes the form and says so", async () => {
    const { api, user } = await open();

    await fill(user, "the old password", "the new password");

    expect(await screen.findByText("Device password changed.")).toBeInTheDocument();
    expect(api.changePassword).toHaveBeenCalledWith("the old password", "the new password");
    expect(screen.queryByLabelText(CURRENT)).not.toBeInTheDocument();
  });

  it("says when fingerprint unlock was turned off", async () => {
    const changePassword = vi.fn().mockResolvedValue({ biometric_turned_off: true });
    const { user } = await open({ changePassword });

    await fill(user, "the old password", "the new password");

    expect(
      await screen.findByText(/Unlock with fingerprint or face is now off/),
    ).toBeInTheDocument();
  });

  it("says nothing about fingerprints when it was not on", async () => {
    const { user } = await open();

    await fill(user, "the old password", "the new password");

    await screen.findByText("Device password changed.");
    expect(screen.queryByText(/fingerprint/)).not.toBeInTheDocument();
  });

  it("says that a forgotten password cannot be reset", async () => {
    await open();
    expect(screen.getByText(/forgotten password cannot be reset/)).toBeInTheDocument();
  });

  it.each([
    ["short", "short", /at least 8/],
    ["long enough", "long enough!", /do not match/],
  ])("does not call the core for %s / %s", async (next, repeat, problem) => {
    const { api, user } = await open();

    await fill(user, "the old password", next, repeat);

    expect(screen.getByRole("alert")).toHaveTextContent(problem);
    expect(api.changePassword).not.toHaveBeenCalled();
  });

  it.each([
    ["wrong_password", /Wrong password/, ""],
    ["weak_password", /at least Fair/, "the old password"],
  ] as const)("keeps the form open after %s", async (code, message, kept) => {
    const changePassword = vi.fn().mockRejectedValue(new IpcCallError({ code, message: null }));
    const { user } = await open({ changePassword });

    await fill(user, "the old password", "the new password");

    expect(await screen.findByRole("alert")).toHaveTextContent(message);
    expect(screen.getByLabelText(CURRENT)).toHaveValue(kept);
    expect(screen.getByLabelText(NEW)).toHaveValue("the new password");
  });

  it("rates the new password only", async () => {
    const ratePassword = vi.fn().mockResolvedValue({ score: 3, warning: null });
    const { user } = await open({ ratePassword });

    await user.type(screen.getByLabelText(CURRENT), "old");
    await user.type(screen.getByLabelText(NEW), "new");

    expect(await screen.findByText("Strength: Good")).toBeInTheDocument();
    expect(ratePassword.mock.calls).toEqual([["new"]]);
  });

  it("forgets what was typed when cancelled", async () => {
    const { user } = await open();
    await user.type(screen.getByLabelText(CURRENT), "typed");

    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await user.click(screen.getByRole("button", { name: "Change device password…" }));

    expect(screen.getByLabelText(CURRENT)).toHaveValue("");
  });
});
