import { Button } from "@/components/ui/button";
import type { FolderView } from "@/ipc/generated/FolderView";

const NO_FOLDER = "__none__";

/** The bar shown while accounts are being selected: what to do with all of them at once. */
export function SelectionBar({
  count,
  folders,
  onSelectAll,
  onMove,
  onCancel,
}: {
  count: number;
  folders: FolderView[];
  onSelectAll: () => void;
  /** `null` moves the accounts out of any folder. */
  onMove: (folderId: string | null) => void;
  onCancel: () => void;
}) {
  return (
    <div
      role="toolbar"
      aria-label="Selected accounts"
      className="sticky top-0 z-10 flex flex-wrap items-center gap-2 rounded-xl border bg-background p-2"
    >
      <span role="status" className="font-semibold">
        {count} selected
      </span>
      <Button variant="outline" size="sm" onClick={onSelectAll}>
        Select all shown
      </Button>
      <select
        aria-label="Move selected to"
        className="rounded-md border bg-background px-2 py-1 text-sm"
        disabled={count === 0}
        value=""
        onChange={(event) =>
          onMove(event.target.value === NO_FOLDER ? null : event.target.value)
        }
      >
        <option value="" disabled>
          Move to…
        </option>
        <option value={NO_FOLDER}>No folder</option>
        {folders.map((folder) => (
          <option key={folder.id} value={folder.id}>
            {folder.name}
          </option>
        ))}
      </select>
      <Button variant="ghost" size="sm" className="ml-auto" onClick={onCancel}>
        Cancel
      </Button>
    </div>
  );
}
