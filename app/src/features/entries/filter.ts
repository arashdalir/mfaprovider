import type { EntryView } from "@/ipc/client";
import type { FolderView } from "@/ipc/generated/FolderView";

/**
 * Entries whose issuer, account, a tag or the name of their folder contains `query` (ignoring
 * case) and that carry `tag`. Searching reaches into folders: it finds the accounts inside
 * them, wherever they are.
 */
export function filterEntries(
  entries: EntryView[],
  query: string,
  tag: string | null,
  folderNames: ReadonlyMap<string, string> = new Map(),
): EntryView[] {
  const needle = query.trim().toLowerCase();
  return entries.filter((entry) => {
    const folderName = entry.folder_id === null ? undefined : folderNames.get(entry.folder_id);
    const matchesText =
      needle === "" ||
      [entry.issuer, entry.account, ...entry.tags, ...(folderName === undefined ? [] : [folderName])].some(
        (text) => text.toLowerCase().includes(needle),
      );
    const matchesTag =
      tag === null || entry.tags.some((candidate) => candidate.toLowerCase() === tag.toLowerCase());
    return matchesText && matchesTag;
  });
}

/** Every tag in use, once each (first spelling wins), sorted ignoring case. */
export function allTags(entries: EntryView[]): string[] {
  const seen = new Map<string, string>();
  for (const tag of entries.flatMap((entry) => entry.tags)) {
    if (!seen.has(tag.toLowerCase())) {
      seen.set(tag.toLowerCase(), tag);
    }
  }
  return [...seen.entries()].sort(([a], [b]) => a.localeCompare(b)).map(([, tag]) => tag);
}

/** Folders whose name contains `query` (ignoring case). */
export function filterFolders(folders: FolderView[], query: string): FolderView[] {
  const needle = query.trim().toLowerCase();
  return folders.filter((folder) => folder.name.toLowerCase().includes(needle));
}
