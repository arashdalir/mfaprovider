import { useEffect, useRef, useState, type PointerEvent } from "react";

/** A card carrying this attribute accepts dropped accounts; its value is a folder id, or "" for "no folder". */
export const DROP_ATTRIBUTE = "data-drop-folder";

/** An account card carrying this attribute accepts a dropped account as "put it here"; the value is its id. */
export const DROP_ENTRY_ATTRIBUTE = "data-drop-entry";

/** A folder to put the account in (`null`: no folder), or an account whose place to take. */
export type DropTarget = { folderId: string | null } | { entryId: string };

export function dropTargetAt(x: number, y: number): DropTarget | null {
  const entryId = document
    .elementFromPoint(x, y)
    ?.closest(`[${DROP_ENTRY_ATTRIBUTE}]`)
    ?.getAttribute(DROP_ENTRY_ATTRIBUTE);
  if (entryId) {
    return { entryId };
  }
  const holder = document.elementFromPoint(x, y)?.closest(`[${DROP_ATTRIBUTE}]`);
  if (!holder) {
    return null;
  }
  const folderId = holder.getAttribute(DROP_ATTRIBUTE) ?? "";
  return { folderId: folderId === "" ? null : folderId };
}

const EDGE_ZONE = 80;
const MAX_SCROLL_STEP = 18;

/** How far to scroll the page, per frame, for a pointer at `y`: nearer the edge, faster. */
export function edgeScrollStep(y: number, viewportHeight: number): number {
  if (y < EDGE_ZONE) {
    return -Math.ceil((MAX_SCROLL_STEP * (EDGE_ZONE - Math.max(y, 0))) / EDGE_ZONE);
  }
  const fromBottom = viewportHeight - y;
  if (fromBottom < EDGE_ZONE) {
    return Math.ceil((MAX_SCROLL_STEP * (EDGE_ZONE - Math.max(fromBottom, 0))) / EDGE_ZONE);
  }
  return 0;
}

export interface DragState {
  entryId: string;
  label: string;
  x: number;
  y: number;
  over: DropTarget | null;
}

export interface GripHandlers {
  onPointerDown: (event: PointerEvent<HTMLElement>) => void;
  onPointerMove: (event: PointerEvent<HTMLElement>) => void;
  onPointerUp: (event: PointerEvent<HTMLElement>) => void;
  onPointerCancel: () => void;
}

/**
 * Dragging an account by its grip, with mouse or finger. Pointer events are used because the
 * browser's own drag-and-drop is unreliable in the phone's web view.
 */
export function useEntryDrag(
  onDrop: (entryId: string, folderId: string | null) => void,
  onReorder: (entryId: string, beforeEntryId: string) => void,
) {
  const [drag, setDrag] = useState<DragState | null>(null);
  const pointer = useRef({ x: 0, y: 0 });
  const dragging = drag !== null;

  // The page is scrolled while the pointer is held near its top or bottom edge, so a long
  // list can be reached; the card under the pointer changes as the page moves.
  useEffect(() => {
    if (!dragging) {
      return;
    }
    let frame = window.requestAnimationFrame(function scroll() {
      const { x, y } = pointer.current;
      const step = edgeScrollStep(y, window.innerHeight);
      if (step !== 0) {
        window.scrollBy(0, step);
        setDrag((current) => current && { ...current, over: dropTargetAt(x, y) });
      }
      frame = window.requestAnimationFrame(scroll);
    });
    return () => window.cancelAnimationFrame(frame);
  }, [dragging]);

  function gripFor(entryId: string, label: string): GripHandlers {
    return {
      onPointerDown: (event) => {
        event.currentTarget.setPointerCapture?.(event.pointerId);
        pointer.current = { x: event.clientX, y: event.clientY };
        setDrag({ entryId, label, x: event.clientX, y: event.clientY, over: null });
      },
      onPointerMove: (event) => {
        const { clientX: x, clientY: y } = event;
        pointer.current = { x, y };
        setDrag((current) => current && { ...current, x, y, over: dropTargetAt(x, y) });
      },
      onPointerUp: (event) => {
        const target = dropTargetAt(event.clientX, event.clientY);
        setDrag(null);
        if (target && "entryId" in target) {
          if (target.entryId !== entryId) {
            onReorder(entryId, target.entryId);
          }
        } else if (target) {
          onDrop(entryId, target.folderId);
        }
      },
      onPointerCancel: () => setDrag(null),
    };
  }

  return { drag, gripFor };
}
