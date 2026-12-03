import { useEffect, useRef, useState } from "react";

/** How far, in pixels, the page has to be pulled down for a sync. */
export const PULL_DISTANCE = 90;

export type Pull = "idle" | "pulling" | "ready";

/**
 * Pulling the page down from its top with a finger. A touch that starts on a drag handle
 * (`touch-none`) belongs to the handle.
 */
export function usePullToSync(onPull: () => void, enabled: boolean): Pull {
  const [pull, setPull] = useState<Pull>("idle");
  const latest = useRef(onPull);

  useEffect(() => {
    latest.current = onPull;
  }, [onPull]);

  useEffect(() => {
    if (!enabled) return;
    let startY: number | null = null;
    let distance = 0;

    function start(event: TouchEvent) {
      const onHandle = (event.target as Element).closest?.(".touch-none");
      const usable = event.touches.length === 1 && window.scrollY <= 0 && !onHandle;
      startY = usable ? event.touches[0].clientY : null;
      distance = 0;
    }
    function move(event: TouchEvent) {
      if (startY === null) return;
      distance = event.touches[0].clientY - startY;
      setPull(distance >= PULL_DISTANCE ? "ready" : distance > 10 ? "pulling" : "idle");
    }
    function end() {
      const pulled = startY !== null && distance >= PULL_DISTANCE;
      startY = null;
      setPull("idle");
      if (pulled) latest.current();
    }
    function cancel() {
      startY = null;
      setPull("idle");
    }

    window.addEventListener("touchstart", start, { passive: true });
    window.addEventListener("touchmove", move, { passive: true });
    window.addEventListener("touchend", end);
    window.addEventListener("touchcancel", cancel);
    return () => {
      window.removeEventListener("touchstart", start);
      window.removeEventListener("touchmove", move);
      window.removeEventListener("touchend", end);
      window.removeEventListener("touchcancel", cancel);
    };
  }, [enabled]);

  return enabled ? pull : "idle";
}
