import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";

import { ApiContext } from "@/ipc/api-context";
import { fakeApi } from "@/test/fake-api";

import { PasswordInput } from "./PasswordInput";

function Form({ disabled = false }: { disabled?: boolean }) {
  const [value, setValue] = useState("");
  return (
    <form>
      <label htmlFor="secret">Device password</label>
      <PasswordInput
        id="secret"
        value={value}
        disabled={disabled}
        onChange={(event) => setValue(event.target.value)}
      />
      <button type="button" onClick={() => setValue("")}>
        Empty
      </button>
    </form>
  );
}

function setUp(disabled = false, api = fakeApi()) {
  render(
    <ApiContext.Provider value={api}>
      <Form disabled={disabled} />
    </ApiContext.Provider>,
  );
  const box = screen.getByLabelText<HTMLInputElement>("Device password");
  return { box, user: userEvent.setup() };
}

const eye = (name: "Show password" | "Hide password") => screen.getByRole("button", { name });

describe("PasswordInput", () => {
  it("tells the shell to expect a system screen when it gets focus", async () => {
    const api = fakeApi({ expectSystemScreen: vi.fn().mockResolvedValue(undefined) });
    const { box, user } = setUp(false, api);

    await user.click(box);

    expect(api.expectSystemScreen).toHaveBeenCalledTimes(1);
  });

  it("starts hidden, and the eye shows and hides what was typed", async () => {
    const { box, user } = setUp();
    await user.type(box, "abc");
    expect(box).toHaveAttribute("type", "password");

    await user.click(eye("Show password"));
    expect(box).toHaveAttribute("type", "text");

    await user.click(eye("Hide password"));
    expect(box).toHaveAttribute("type", "password");
  });

  it("is hidden again once emptied", async () => {
    const { box, user } = setUp();
    await user.type(box, "abc");
    await user.click(eye("Show password"));

    await user.click(screen.getByRole("button", { name: "Empty" }));

    expect(box).toHaveAttribute("type", "password");
  });

  it("can be shown before anything is typed", async () => {
    const { box, user } = setUp();
    await user.click(eye("Show password"));
    await user.type(box, "a");
    expect(box).toHaveAttribute("type", "text");
  });

  it("turns its eye off while disabled", () => {
    setUp(true);
    expect(eye("Show password")).toBeDisabled();
  });
});
