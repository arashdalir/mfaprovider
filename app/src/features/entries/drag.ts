import { useState, type PointerEvent } from "react";

/** A card carrying this attribute accepts dropped accounts; its value is a folder id, or "" for "no folder". */
export const DROP_ATTRIBUTE = "data-drop-folder";

export interface DropTarget {
  folderId: string | null;
}

export function dropTargetAt(x: number, y: number): DropTarget | null {
  const holder = document.elementFromPoint(x, y)?.closest(`[${DROP_ATTRIBUTE}]`);
  if (!holder) {
    return null;
  }
  const folderId = holder.getAttribute(DROP_ATTRIBUTE) ?? "";
  return { folderId: folderId === "" ? null : folderId };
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
export function useEntryDrag(onDrop: (entryId: string, folderId: string | null) => void) {
  const [drag, setDrag] = useState<DragState | null>(null);

  function gripFor(entryId: string, label: string): GripHandlers {
    return {
      onPointerDown: (event) => {
        event.currentTarget.setPointerCapture?.(event.pointerId);
        setDrag({ entryId, label, x: event.clientX, y: event.clientY, over: null });
      },
      onPointerMove: (event) => {
        const { clientX: x, clientY: y } = event;
        setDrag((current) => current && { ...current, x, y, over: dropTargetAt(x, y) });
      },
      onPointerUp: (event) => {
        const target = dropTargetAt(event.clientX, event.clientY);
        setDrag(null);
        if (target) {
          onDrop(entryId, target.folderId);
        }
      },
      onPointerCancel: () => setDrag(null),
    };
  }

  return { drag, gripFor };
}
