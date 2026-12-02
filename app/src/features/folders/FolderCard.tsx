import { Pencil } from "lucide-react";

import { CARD_CLASS, CARD_TITLE_CLASS, COMPACT_CARD_CLASS } from "@/components/ItemCard";
import { Button } from "@/components/ui/button";
import { DROP_ATTRIBUTE } from "@/features/entries/drag";
import type { FolderView } from "@/ipc/generated/FolderView";
import { cn } from "@/lib/utils";

import { FolderBadge } from "./looks";

export function countText(count: number): string {
  return count === 1 ? "1 account" : `${count} accounts`;
}

/**
 * A folder on the list: it shows its icon, name and how many accounts it holds. When `compact`
 * it has the same half-width shape as an account's card: name on top, the count on its own line.
 */
export function FolderCard({
  folder,
  onOpen,
  onEdit,
  dropHere = false,
  compact = false,
  keptIn,
}: {
  folder: FolderView;
  onOpen: () => void;
  onEdit: () => void;
  /** An account is being dragged over this folder. */
  dropHere?: boolean;
  compact?: boolean;
  /** Where the folder is kept, when there is more than one place to choose from. */
  keptIn?: string;
}) {
  const count = (
    <span className="block text-sm text-muted-foreground">
      {countText(folder.account_count)}
      {keptIn !== undefined && <span className="block text-xs">{keptIn}</span>}
    </span>
  );
  return (
    <li
      {...{ [DROP_ATTRIBUTE]: folder.id }}
      className={cn(compact ? COMPACT_CARD_CLASS : CARD_CLASS, dropHere && "border-primary ring-2 ring-primary")}
    >
      <button
        type="button"
        aria-label={`Open folder ${folder.name}`}
        onClick={onOpen}
        className="flex min-w-0 flex-1 items-center gap-3 rounded-lg text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
      >
        <FolderBadge color={folder.color} icon={folder.icon} />
        <span className="min-w-0 flex-1">
          <span className={`block ${CARD_TITLE_CLASS}`}>{folder.name}</span>
          {!compact && count}
        </span>
      </button>
      <Button variant="ghost" size="icon" aria-label={`Edit folder ${folder.name}`} onClick={onEdit}>
        <Pencil />
      </Button>
      {compact && <div className="w-full">{count}</div>}
    </li>
  );
}
