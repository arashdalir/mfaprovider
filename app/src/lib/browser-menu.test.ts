import { fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { suppressBrowserMenu } from "./browser-menu";

let stop: () => void;

beforeEach(() => {
  stop = suppressBrowserMenu(document);
});

afterEach(() => {
  stop();
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});

/** True if a right-click on the element would still open the browser's menu. */
function opensBrowserMenu(html: string, selector = "body > *") {
  document.body.innerHTML = html;
  return fireEvent.contextMenu(document.querySelector(selector)!);
}

describe("suppressBrowserMenu", () => {
  it.each([
    "<p>an account</p>",
    "<button>Copy</button>",
    "<input type='checkbox'>",
    "<input type='radio'>",
    "<input type='file'>",
    "<select><option>All tags</option></select>",
    "<input type='text' disabled>",
  ])("keeps the browser's menu away from %s", (html) => {
    expect(opensBrowserMenu(html)).toBe(false);
  });

  it.each([
    "<input>",
    "<input type='text'>",
    "<input type='search'>",
    "<input type='number'>",
    "<textarea></textarea>",
  ])("leaves it in a text box, for pasting: %s", (html) => {
    expect(opensBrowserMenu(html)).toBe(true);
  });

  it("keeps it away from a password box on a desktop", () => {
    expect(opensBrowserMenu("<input type='password'>")).toBe(false);
  });

  it("keeps it away from a password box while the password is shown", () => {
    expect(opensBrowserMenu("<input type='text' data-password-box>")).toBe(false);
  });

  it("leaves it in a hidden box that is not for a password", () => {
    expect(opensBrowserMenu("<input type='password' data-keeps-menu>")).toBe(true);
  });

  it.each(["Android", "iPhone", "iPad"])(
    "leaves it in a password box on %s, where long press is how to paste",
    (system) => {
      vi.spyOn(window.navigator, "userAgent", "get").mockReturnValue(`Mozilla/5.0 (${system})`);
      expect(opensBrowserMenu("<input type='password'>")).toBe(true);
    },
  );

  it("covers what is inside an element too", () => {
    expect(opensBrowserMenu("<button><span>Show</span></button>", "span")).toBe(false);
  });

  it("can be undone", () => {
    stop();
    expect(opensBrowserMenu("<p>text</p>")).toBe(true);
  });
});
