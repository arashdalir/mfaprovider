import type { FolderView } from "@/ipc/generated/FolderView";

const key = (folder: FolderView) => folder.name.trim().toLowerCase();

export const sameName = (a: FolderView, b: FolderView) => key(a) === key(b);

/** The first folder that has the name of one before it, with that one; `null` if none does. */
export function foldersSharingAName(folders: FolderView[]) {
  for (const [index, later] of folders.entries()) {
    const first = folders.slice(0, index).find((earlier) => sameName(earlier, later));
    if (first) {
      return { first, later };
    }
  }
  return null;
}
