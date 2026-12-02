import { act, render, renderHook, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { DROP_ATTRIBUTE, dropTargetAt, useEntryDrag } from "./drag";

function placeUnderPointer(element: Element | null) {
  document.elementFromPoint = vi.fn(() => element);
}

afterEach(() => {
  document.body.innerHTML = "";
});

describe("dropTargetAt", () => {
  it("finds the folder card under the pointer, even from a child element", () => {
    render(
      <div {...{ [DROP_ATTRIBUTE]: "f1" }}>
        <span data-testid="inner">Work</span>
      </div>,
    );
    placeUnderPointer(screen.getByTestId("inner"));
    expect(dropTargetAt(1, 1)).toEqual({ folderId: "f1" });
  });

  it("reads an empty value as no folder", () => {
    render(<div data-testid="top" {...{ [DROP_ATTRIBUTE]: "" }} />);
    placeUnderPointer(screen.getByTestId("top"));
    expect(dropTargetAt(1, 1)).toEqual({ folderId: null });
  });

  it("finds nothing over plain content or outside the page", () => {
    render(<p data-testid="plain">text</p>);
    placeUnderPointer(screen.getByTestId("plain"));
    expect(dropTargetAt(1, 1)).toBeNull();
    placeUnderPointer(null);
    expect(dropTargetAt(1, 1)).toBeNull();
  });
});

describe("useEntryDrag", () => {
  function grip(onDrop = vi.fn()) {
    render(<button data-testid="grip" />);
    const { result } = renderHook(() => useEntryDrag(onDrop));
    const handlers = result.current.gripFor("e1", "GitHub · me");
    return { result, handlers, onDrop };
  }

  const at = (x: number, y: number) => ({ clientX: x, clientY: y, pointerId: 1 });

  it("drops the account on the folder under the pointer", () => {
    render(<div data-testid="folder" {...{ [DROP_ATTRIBUTE]: "f1" }} />);
    const { result, handlers, onDrop } = grip();
    placeUnderPointer(screen.getByTestId("folder"));
    act(() => handlers.onPointerDown({ ...at(5, 5), currentTarget: document.body } as never));
    act(() => handlers.onPointerMove(at(6, 6) as never));
    expect(result.current.drag?.over).toEqual({ folderId: "f1" });
    act(() => handlers.onPointerUp(at(6, 6) as never));
    expect(onDrop).toHaveBeenCalledWith("e1", "f1");
    expect(result.current.drag).toBeNull();
  });

  it("does nothing when released over no card", () => {
    const { result, handlers, onDrop } = grip();
    placeUnderPointer(null);
    act(() => handlers.onPointerDown({ ...at(5, 5), currentTarget: document.body } as never));
    act(() => handlers.onPointerUp(at(9, 9) as never));
    expect(onDrop).not.toHaveBeenCalled();
    expect(result.current.drag).toBeNull();
  });

  it("ends the drag when the pointer is cancelled", () => {
    const { result, handlers, onDrop } = grip();
    act(() => handlers.onPointerDown({ ...at(5, 5), currentTarget: document.body } as never));
    expect(result.current.drag?.entryId).toBe("e1");
    act(() => handlers.onPointerCancel());
    expect(result.current.drag).toBeNull();
    expect(onDrop).not.toHaveBeenCalled();
  });
});
