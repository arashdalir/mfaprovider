import { act, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import { fakeApi } from "@/test/fake-api";

import { PasswordStrengthMeter } from "./PasswordStrengthMeter";

function setUp(ratePassword: VaultApi["ratePassword"]) {
  const api = fakeApi({ ratePassword });
  const meter = (password: string) => (
    <ApiContext.Provider value={api}>
      <PasswordStrengthMeter password={password} />
    </ApiContext.Provider>
  );
  const { rerender } = render(meter(""));
  return { type: (password: string) => rerender(meter(password)) };
}

const rating = (score: number, warning: string | null = null) => ({ score, warning });

describe("PasswordStrengthMeter", () => {
  it("says nothing and asks nothing before anything is typed", () => {
    const ratePassword = vi.fn().mockResolvedValue(rating(0));
    setUp(ratePassword);
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
    expect(ratePassword).not.toHaveBeenCalled();
  });

  it.each([
    [0, "Very weak"],
    [1, "Weak"],
    [2, "Fair"],
    [3, "Good"],
    [4, "Strong"],
  ])("says in words what score %i means", async (score, words) => {
    const { type } = setUp(vi.fn().mockResolvedValue(rating(score)));
    type("something");
    expect(await screen.findByText(`Strength: ${words}`)).toBeInTheDocument();
  });

  it("passes on what makes a password easy to guess", async () => {
    const { type } = setUp(vi.fn().mockResolvedValue(rating(0, "This is a top-10 password.")));
    type("password");
    expect(await screen.findByText("This is a top-10 password.")).toBeInTheDocument();
  });

  it("suggests unrelated words only below a good score", async () => {
    const ratePassword = vi.fn(async (password: string) => rating(password === "weak" ? 2 : 3));
    const { type } = setUp(ratePassword);

    type("weak");
    expect(await screen.findByText(/unrelated words/)).toBeInTheDocument();

    type("better");
    expect(await screen.findByText("Strength: Good")).toBeInTheDocument();
    expect(screen.queryByText(/unrelated words/)).not.toBeInTheDocument();
  });

  it("asks once for what was typed in quick succession", async () => {
    const ratePassword = vi.fn().mockResolvedValue(rating(1));
    const { type } = setUp(ratePassword);

    type("a");
    type("ab");
    type("abc");

    await screen.findByText("Strength: Weak");
    expect(ratePassword.mock.calls).toEqual([["abc"]]);
  });

  it("ignores a late answer about an earlier password", async () => {
    let answerFirst: (value: { score: number; warning: null }) => void = () => {};
    const ratePassword = vi.fn((password: string) =>
      password === "first"
        ? new Promise<{ score: number; warning: null }>((resolve) => (answerFirst = resolve))
        : Promise.resolve({ score: 4, warning: null }),
    );
    const { type } = setUp(ratePassword);

    type("first");
    await vi.waitFor(() => expect(ratePassword).toHaveBeenCalledWith("first"));
    type("second");
    await screen.findByText("Strength: Strong");
    await act(async () => answerFirst({ score: 0, warning: null }));

    expect(screen.getByText("Strength: Strong")).toBeInTheDocument();
  });

  it.each([
    [1, true],
    [2, false],
  ])("says when score %i is not enough to be chosen: %s", async (score, refused) => {
    const { type } = setUp(vi.fn().mockResolvedValue(rating(score)));
    type("something");
    await screen.findByText(/^Strength:/);
    expect(screen.queryByText(/at least Fair is needed/) !== null).toBe(refused);
  });

  it("disappears when the box is emptied", async () => {
    const { type } = setUp(vi.fn().mockResolvedValue(rating(1)));
    type("abc");
    await screen.findByText("Strength: Weak");
    type("");
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
  });

  it("shows nothing if the password cannot be rated", async () => {
    const ratePassword = vi.fn().mockRejectedValue(new Error("no answer"));
    const { type } = setUp(ratePassword);
    type("abc");
    await vi.waitFor(() => expect(ratePassword).toHaveBeenCalled());
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
  });
});
