import { Pencil } from "lucide-react";

import { CARD_CLASS, CARD_TITLE_CLASS } from "@/components/ItemCard";
import { Button } from "@/components/ui/button";
import { DROP_ATTRIBUTE } from "@/features/entries/drag";
import type { FolderView } from "@/ipc/generated/FolderView";
import { cn } from "@/lib/utils";

import { FolderBadge } from "./looks";

export function countText(count: number): string {
  return count === 1 ? "1 account" : `${count} accounts`;
}

/**
/** A folder on the list: its icon and name on the first line, how many accounts it holds on the second. */
export function FolderCard({
  folder,
  onOpen,
  onEdit,
  dropHere = false,
  keptIn,
}: {
  folder: FolderView;
  onOpen: () => void;
  onEdit: () => void;
  /** An account is being dragged over this folder. */
  dropHere?: boolean;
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
      className={cn(CARD_CLASS, dropHere && "border-primary ring-2 ring-primary")}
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
        </span>
      </button>
      <Button variant="ghost" size="icon" aria-label={`Edit folder ${folder.name}`} onClick={onEdit}>
        <Pencil />
      </Button>
      <div className="w-full">{count}</div>
    </li>
  );
}
