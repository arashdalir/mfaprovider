import { GripVertical, Pencil } from "lucide-react";

import { CARD_CLASS, CARD_TITLE_CLASS } from "@/components/ItemCard";
import { Button } from "@/components/ui/button";
import { DROP_ATTRIBUTE, type GripHandlers } from "@/features/entries/drag";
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
  grip,
}: {
  folder: FolderView;
  onOpen: () => void;
  onEdit: () => void;
  /** An account or another folder is being dragged over this folder. */
  dropHere?: boolean;
  /** Where the folder is kept, when there is more than one place to choose from. */
  keptIn?: string;
  /** The handle that reorders folders; absent where the order cannot be changed. */
  grip?: GripHandlers;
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
      <div className="flex w-full items-center gap-2">
        {grip && (
          <button
            type="button"
            aria-label={`Move folder ${folder.name}`}
            className="-ml-1 flex size-8 shrink-0 cursor-grab touch-none items-center justify-center rounded-md text-muted-foreground active:cursor-grabbing"
            {...grip}
          >
            <GripVertical className="size-5" />
          </button>
        )}
        {count}
      </div>
    </li>
  );
}
