import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { DEFAULT_ICON, FOLDER_ICONS, FolderBadge } from "./looks";

describe("folder icons", () => {
  it.each(["redcross", "medicine", "web", "server"])("offers %s", (name) => {
    expect(FOLDER_ICONS[name]).toBeDefined();
    expect(FOLDER_ICONS[name]).not.toBe(FOLDER_ICONS[DEFAULT_ICON]);
  });

  it("falls back to the default look for a name from a newer app", () => {
    const { container } = render(<FolderBadge color="blue" icon="from-the-future" />);
    expect(container.querySelector("svg")).not.toBeNull();
  });
});
