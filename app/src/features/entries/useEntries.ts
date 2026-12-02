import { useCallback, useEffect, useRef, useState } from "react";

import { useApi } from "@/ipc/api-context";
import type { EntryView } from "@/ipc/client";
import type { FolderView } from "@/ipc/generated/FolderView";
import { describeError } from "@/ipc/error-message";

const REFRESH_MS = 1000;

/**
 * The entries with their current codes, and the folders, refreshed every second so countdowns
 * and counts stay true.
 */
export function useEntries(): {
  entries: EntryView[] | null;
  folders: FolderView[];
  error: string | null;
  reload: () => Promise<void>;
} {
  const api = useApi();
  const [entries, setEntries] = useState<EntryView[] | null>(null);
  const [folders, setFolders] = useState<FolderView[]>([]);
  const [error, setError] = useState<string | null>(null);
  const active = useRef(true);

  const reload = useCallback(async () => {
    try {
      const [list, folderList] = await Promise.all([api.listEntries(), api.listFolders()]);
      if (active.current) {
        setEntries(list);
        setFolders(folderList);
        setError(null);
      }
    } catch (failure) {
      if (active.current) {
        setError(describeError(failure));
      }
    }
  }, [api]);

  useEffect(() => {
    active.current = true;
    const first = setTimeout(() => void reload(), 0);
    const timer = setInterval(() => void reload(), REFRESH_MS);
    return () => {
      active.current = false;
      clearTimeout(first);
      clearInterval(timer);
    };
  }, [reload]);

  return { entries, folders, error, reload };
}
