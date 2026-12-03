import { act, render, renderHook, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  DROP_ATTRIBUTE,
  DROP_ENTRY_ATTRIBUTE,
  dropTargetAt,
  edgeScrollStep,
  useEntryDrag,
} from "./drag";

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
  function grip(onDrop = vi.fn(), onReorder = vi.fn()) {
    render(<button data-testid="grip" />);
    const { result } = renderHook(() => useEntryDrag(onDrop, onReorder));
    const handlers = result.current.gripFor("e1", "GitHub · me");
    return { result, handlers, onDrop, onReorder };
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

  it("asks to take another account's place when released over its card", () => {
    render(<div data-testid="other" {...{ [DROP_ENTRY_ATTRIBUTE]: "e2" }} />);
    const { handlers, onDrop, onReorder } = grip();
    placeUnderPointer(screen.getByTestId("other"));
    act(() => handlers.onPointerDown({ ...at(5, 5), currentTarget: document.body } as never));
    act(() => handlers.onPointerUp(at(6, 6) as never));
    expect(onReorder).toHaveBeenCalledWith("e1", "e2");
    expect(onDrop).not.toHaveBeenCalled();
  });

  it("does nothing when released over its own card", () => {
    render(<div data-testid="self" {...{ [DROP_ENTRY_ATTRIBUTE]: "e1" }} />);
    const { handlers, onDrop, onReorder } = grip();
    placeUnderPointer(screen.getByTestId("self"));
    act(() => handlers.onPointerDown({ ...at(5, 5), currentTarget: document.body } as never));
    act(() => handlers.onPointerUp(at(6, 6) as never));
    expect(onReorder).not.toHaveBeenCalled();
    expect(onDrop).not.toHaveBeenCalled();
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

describe("edgeScrollStep", () => {
  it("scrolls up near the top, down near the bottom, faster nearer the edge", () => {
    expect(edgeScrollStep(500, 800)).toBe(0);
    expect(edgeScrollStep(70, 800)).toBeLessThan(0);
    expect(edgeScrollStep(5, 800)).toBeLessThan(edgeScrollStep(70, 800));
    expect(edgeScrollStep(730, 800)).toBeGreaterThan(0);
    expect(edgeScrollStep(795, 800)).toBeGreaterThan(edgeScrollStep(730, 800));
  });

  it("stays within the maximum even for a pointer outside the window", () => {
    expect(edgeScrollStep(-50, 800)).toBe(-18);
    expect(edgeScrollStep(900, 800)).toBe(18);
  });
});

describe("scrolling while dragging", () => {
  it("scrolls the page while the pointer is held at the bottom edge, and stops on release", () => {
    const frames: FrameRequestCallback[] = [];
    vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => frames.push(callback));
    vi.stubGlobal("cancelAnimationFrame", vi.fn());
    const scrollBy = vi.fn();
    window.scrollBy = scrollBy;
    placeUnderPointer(null);
    const { result } = renderHook(() => useEntryDrag(vi.fn(), vi.fn()));
    const handlers = result.current.gripFor("e1", "GitHub · me");
    const at = (y: number) => ({ clientX: 5, clientY: y, pointerId: 1 });

    act(() => handlers.onPointerDown({ ...at(window.innerHeight - 5), currentTarget: document.body } as never));
    act(() => frames.shift()?.(0));
    expect(scrollBy).toHaveBeenCalledWith(0, expect.any(Number));
    expect(scrollBy.mock.calls[0][1]).toBeGreaterThan(0);

    act(() => handlers.onPointerUp(at(window.innerHeight - 5) as never));
    expect(result.current.drag).toBeNull();
    vi.unstubAllGlobals();
  });
});
