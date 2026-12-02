import type { ReactNode } from "react";

import { cn } from "@/lib/utils";

/** The look an account and a folder share: a card with a badge, a title and what belongs to it. */
export const CARD_CLASS = "flex items-center gap-3 rounded-xl border p-3";

/** The title of a card: larger and bolder than the text around it, so names are easy to read. */
export const CARD_TITLE_CLASS = "truncate text-base font-semibold";

export function ItemBadge({ className, children }: { className?: string; children: ReactNode }) {
  return (
    <span
      aria-hidden
      className={cn(
        "flex size-10 shrink-0 items-center justify-center rounded-lg bg-muted text-base font-semibold text-muted-foreground",
        className,
      )}
    >
      {children}
    </span>
  );
}

/** The half-width card used when cards sit two to a row: accounts and folders share this size. */
export const COMPACT_CARD_CLASS =
  "flex min-h-24 flex-wrap content-start items-center gap-x-2 gap-y-1 rounded-xl border p-2";
