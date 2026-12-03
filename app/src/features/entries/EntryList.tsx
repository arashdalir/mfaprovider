import { ArrowLeft, Pencil } from "lucide-react";
import { useMemo, useState } from "react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { FolderBadge } from "@/features/folders/looks";
import { FolderCard } from "@/features/folders/FolderCard";
import { foldersSharingAName } from "@/features/folders/same-name";
import { useSyncTargets } from "@/features/sync/useSyncTargets";
import { useApi } from "@/ipc/api-context";
import type { EntryView } from "@/ipc/client";
import { describeError } from "@/ipc/error-message";
import type { FolderView } from "@/ipc/generated/FolderView";
import { useBack } from "@/lib/use-back";
import { cn } from "@/lib/utils";

import { loadSettings } from "@/features/settings/settings";

import { copyWithAutoClear } from "./clipboard";
import { DROP_ATTRIBUTE, useEntryDrag } from "./drag";
import type { StartWith } from "./EntryForm";
import { EntryRow } from "./EntryRow";
import { allTags, filterEntries, filterFolders } from "./filter";
import { SelectionBar } from "./SelectionBar";
import { useEntries } from "./useEntries";

function copyWithConfiguredDelay(text: string): Promise<void> {
  return copyWithAutoClear(text, loadSettings().clipboardClearSeconds * 1000);
}

export type OpenFolder = [id: string | null, set: (id: string | null) => void];

export function EntryList({
  onEdit,
  onEditFolder,
  copy = copyWithConfiguredDelay,
  openFolder,
}: {
  onEdit: (entry: EntryView, startWith?: StartWith) => void;
  /** Opens the folder editor: for a folder, or `null` for a new one. */
  onEditFolder: (folder: FolderView | null, startMerging?: boolean) => void;
  copy?: (text: string) => Promise<void>;
  /** The open folder, kept by a parent that outlives this list; otherwise the list keeps it. */
  openFolder?: OpenFolder;
}) {
  const api = useApi();
  const { entries, folders, error, reload } = useEntries();
  const targets = useSyncTargets();
  const keptIn = (folder: FolderView) => {
    if (targets.length < 2) {
      return undefined;
    }
    const target = targets.find((candidate) => candidate.id === folder.sync_target);
    return target ? `Kept in ${target.name}` : "Kept on this device only";
  };
  const [query, setQuery] = useState("");
  const [tag, setTag] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const ownFolder = useState<string | null>(null);
  const [openId, setOpenId] = openFolder ?? ownFolder;
  /** The ids chosen so far; `null` when not selecting. */
  const [selection, setSelection] = useState<ReadonlySet<string> | null>(null);

  const tags = useMemo(() => allTags(entries ?? []), [entries]);
  const folderNames = useMemo(
    () => new Map(folders.map((folder) => [folder.id, folder.name])),
    [folders],
  );
  // A folder that is gone (deleted on another device) closes itself.
  const open = folders.find((folder) => folder.id === openId) ?? null;
  useBack(open === null ? null : () => setOpenId(null));
  const { hideCodes, twoColumns } = loadSettings();
  const searching = query.trim() !== "" || tag !== null;

  async function run(action: () => Promise<unknown>, success?: string) {
    try {
      await action();
      setNotice(success ?? null);
      await reload();
    } catch (failure) {
      setNotice(describeError(failure));
    }
  }

  const { drag, gripFor } = useEntryDrag(
    (entryId, folderId) => {
      const dropped = entries?.find((entry) => entry.id === entryId);
      if (dropped && dropped.folder_id !== folderId) {
        void run(() => api.putEntryInFolder(entryId, folderId));
      }
    },
    (entryId, otherId) => {
      const position = entries?.findIndex((entry) => entry.id === otherId) ?? -1;
      if (position >= 0) {
        void run(() => api.moveEntry(entryId, position));
      }
    },
  );
  // Folders use the same gesture; a folder dropped on a folder takes its place.
  const { drag: folderDrag, gripFor: folderGripFor } = useEntryDrag(
    (folderId, otherId) => {
      const position = folders.findIndex((folder) => folder.id === otherId);
      if (position >= 0 && otherId !== folderId) {
        void run(() => api.moveFolder(folderId, position));
      }
    },
    () => undefined,
  );
  const folderOver = folderDrag?.over ?? null;
  const placeOfFolder =
    folderOver && "folderId" in folderOver && folderOver.folderId !== folderDrag?.entryId
      ? folderOver.folderId
      : undefined;
  const over = drag?.over ?? null;
  const overFolder = over && "folderId" in over ? over.folderId : undefined;
  const overEntry = over && "entryId" in over ? over.entryId : undefined;

  const twins = !searching && open === null ? foldersSharingAName(folders) : null;

  if (entries === null) {
    return error ? (
      <p role="alert" className="text-destructive">
        {error}
      </p>
    ) : (
      <p className="text-muted-foreground">Loading accounts…</p>
    );
  }

  const found = searching ? filterEntries(entries, query, tag, folderNames) : null;
  const foundFolders = searching && tag === null ? filterFolders(folders, query) : [];
  const visible =
    found ??
    entries.filter((entry) =>
      open === null
        ? entry.folder_id === null || !folderNames.has(entry.folder_id)
        : entry.folder_id === open.id,
    );

  /** The name of the folder an account is in, if that folder exists. */
  const folderOf = (entry: EntryView) =>
    entry.folder_id === null ? undefined : folderNames.get(entry.folder_id);

  function toggleSelected(id: string) {
    setSelection((current) => {
      const next = new Set(current);
      if (!next.delete(id)) {
        next.add(id);
      }
      return next;
    });
  }

  const moveSelected = (folderId: string | null) => {
    const moving = entries.filter(
      (entry) => selection?.has(entry.id) && entry.folder_id !== folderId,
    );
    const target = folderId === null ? "no folder" : (folderNames.get(folderId) ?? "the folder");
    void run(async () => {
      for (const entry of moving) {
        await api.putEntryInFolder(entry.id, folderId);
      }
      setSelection(null);
    }, `Moved ${moving.length} ${moving.length === 1 ? "account" : "accounts"} to ${target}.`);
  };

  function rows() {
    return visible.map((entry) => {
      return (
        <EntryRow
          key={entry.id}
          entry={entry}
          folderName={
            searching && entry.folder_id !== null ? folderNames.get(entry.folder_id) : undefined
          }
          hideCodes={hideCodes}
          compact={twoColumns}
          grip={
            searching
              ? undefined
              : gripFor(entry.id, `${entry.issuer} · ${entry.account}`)
          }
          selection={
            selection ? {
              selected: selection.has(entry.id),
              onToggle: () => toggleSelected(entry.id),
            } : undefined
          }
          onSelect={() => setSelection(new Set([entry.id]))}
          onMoveOut={
            folderOf(entry) === undefined
              ? undefined
              : () =>
                  void run(
                    () => api.putEntryInFolder(entry.id, null),
                    `Moved out of ${folderOf(entry)}.`,
                  )
          }
          onCopy={(code) => void run(() => copy(code), "Code copied. It will be cleared shortly.")}
          onNextCode={() => void run(() => api.advanceCounter(entry.id))}
          onEdit={(startWith) => onEdit(entry, startWith)}
          dropHere={overEntry === entry.id && drag?.entryId !== entry.id}
        />
      );
    });
  }

  function nothing() {
    if (searching) {
      return "No account matches.";
    }
    if (open !== null) {
      return "No accounts in this folder yet. Open an account and choose this folder for it.";
    }
    return folders.length === 0 ? "No accounts yet." : null;
  }

  const empty =
    visible.length === 0 &&
    foundFolders.length === 0 &&
    (searching || open !== null || folders.length === 0);

  return (
    <section aria-label="Accounts" className="flex flex-col gap-3">
      <div className="flex gap-2">
        <Input
          type="search"
          aria-label="Search accounts"
          placeholder="Search"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        <select
          aria-label="Filter by tag"
          className="rounded-md border bg-background px-2"
          value={tag ?? ""}
          onChange={(event) => setTag(event.target.value === "" ? null : event.target.value)}
        >
          <option value="">All tags</option>
          {tags.map((name) => (
            <option key={name} value={name}>
              {name}
            </option>
          ))}
        </select>
      </div>
      {selection && (
        <SelectionBar
          count={selection.size}
          folders={folders}
          onSelectAll={() => setSelection(new Set(visible.map((entry) => entry.id)))}
          onMove={moveSelected}
          onCancel={() => setSelection(null)}
        />
      )}
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
      <p role="status" className="min-h-5 text-sm text-muted-foreground">
        {notice}
      </p>
      {!searching && open !== null && (
        <div
          {...{ [DROP_ATTRIBUTE]: "" }}
          className={cn(
            "flex items-center gap-2 rounded-xl",
            overFolder === null && "ring-2 ring-primary",
          )}
        >
          <Button
            variant="ghost"
            size="icon"
            aria-label="Back to all accounts"
            onClick={() => setOpenId(null)}
          >
            <ArrowLeft />
          </Button>
          <FolderBadge color={open.color} icon={open.icon} />
          <h2 className="min-w-0 flex-1 truncate text-lg font-semibold">{open.name}</h2>
          <Button
            variant="ghost"
            size="icon"
            aria-label={`Edit folder ${open.name}`}
            onClick={() => onEditFolder(open)}
          >
            <Pencil />
          </Button>
        </div>
      )}
      {!searching && open === null && (
        <Button variant="outline" className="self-start" onClick={() => onEditFolder(null)}>
          New folder
        </Button>
      )}
      {twins && (
        <div className="flex flex-wrap items-center gap-2 rounded-md border p-3 text-sm">
          <span>Two folders are called {twins.first.name}.</span>
          <Button size="sm" variant="outline" onClick={() => onEditFolder(twins.later, true)}>
            Merge them…
          </Button>
        </div>
      )}
      {empty ? (
        <p className="text-muted-foreground">{nothing()}</p>
      ) : (
        <ul className={twoColumns ? "grid grid-cols-2 gap-2" : "flex flex-col gap-2"}>
          {searching
            ? foundFolders.map((folder) => (
                <FolderCard
                  key={folder.id}
                  folder={folder}
                  onOpen={() => {
                    setQuery("");
                    setTag(null);
                    setOpenId(folder.id);
                  }}
                  onEdit={() => onEditFolder(folder)}
                  keptIn={keptIn(folder)}
                />
              ))
            : open === null &&
              folders.map((folder) => (
                <FolderCard
                  key={folder.id}
                  folder={folder}
                  onOpen={() => setOpenId(folder.id)}
                  onEdit={() => onEditFolder(folder)}
                  dropHere={overFolder === folder.id || placeOfFolder === folder.id}
                  grip={folderGripFor(folder.id, folder.name)}
                  keptIn={keptIn(folder)}
                />
              ))}
          {rows()}
        </ul>
      )}
      {(drag ?? folderDrag) && (
        <div
          aria-hidden
          style={{ left: (drag ?? folderDrag)?.x, top: (drag ?? folderDrag)?.y }}
          className="pointer-events-none fixed z-50 max-w-60 -translate-x-1/2 -translate-y-full truncate rounded-lg border bg-background px-3 py-2 text-sm font-semibold shadow-lg"
        >
          {(drag ?? folderDrag)?.label}
        </div>
      )}
    </section>
  );
}
