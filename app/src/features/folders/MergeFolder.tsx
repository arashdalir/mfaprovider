import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { useApi } from "@/ipc/api-context";
import type { EntryView } from "@/ipc/client";
import { describeError } from "@/ipc/error-message";
import type { FolderMergeView } from "@/ipc/generated/FolderMergeView";
import type { FolderView } from "@/ipc/generated/FolderView";

import { sameName } from "./same-name";

const accounts = (count: number) => (count === 1 ? "1 account" : `${count} accounts`);

/** Merging `folder` into another one that stays (ADR-0039): choose, look, confirm. */
export function MergeFolder({
  folder,
  onDone,
  onCancel,
}: {
  folder: FolderView;
  onDone: () => void;
  onCancel: () => void;
}) {
  const api = useApi();
  const { others, entries, problem, setProblem } = useChoices(folder);
  const [chosen, setChosen] = useState<string | null>(null);
  const into =
    chosen ?? (others.find((other) => sameName(other, folder)) ?? others[0])?.id ?? null;
  const [found, setFound] = useState<{ into: string; plan: FolderMergeView } | null>(null);
  // A preview of another choice is never shown for this one.
  const plan = found?.into === into ? found.plan : null;
  const [dropped, setDropped] = useState<ReadonlySet<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const target = others.find((other) => other.id === into);

  useEffect(() => {
    if (into === null) return;
    let current = true;
    api.previewFolderMerge(folder.id, into).then(
      (view) => current && setFound({ into, plan: view }),
      (error: unknown) => current && setProblem(describeError(error)),
    );
    return () => {
      current = false;
    };
  }, [api, folder.id, into, setProblem]);

  async function merge() {
    if (into === null) return;
    setBusy(true);
    try {
      await api.mergeFolders(folder.id, into, [...dropped]);
      onDone();
    } catch (error) {
      setProblem(describeError(error));
      setBusy(false);
    }
  }

  function toggle(id: string) {
    setDropped((current) => {
      const next = new Set(current);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  }

  const entry = (id: string) => entries.find((candidate) => candidate.id === id);
  const title = (id: string) => {
    const found = entry(id);
    return found ? `${found.issuer} · ${found.account}` : "An account";
  };

  return (
    <section aria-label="Merge folders" className="flex flex-col gap-4">
      <h2 className="text-lg font-semibold">Merge {folder.name} into another folder</h2>
      <div className="flex flex-col gap-2">
        <Label htmlFor="merge-into">Folder that stays</Label>
        <select
          id="merge-into"
          className="h-9 rounded-md border bg-background px-2 text-sm"
          value={into ?? ""}
          onChange={(event) => {
            setChosen(event.target.value);
            setDropped(new Set());
          }}
        >
          {others.map((other) => (
            <option key={other.id} value={other.id}>
              {other.name} ({accounts(other.account_count)})
            </option>
          ))}
        </select>
      </div>
      {plan && target && (
        <div className="flex flex-col gap-3 text-sm">
          <p>
            {accounts(plan.accounts_moved)} will move into {target.name}, which keeps its look and
            sync file. This folder is then deleted.
          </p>
          {plan.identical.length > 0 && (
            <div>
              <p>These copies are identical to an account that stays, and will be deleted:</p>
              <ul className="list-disc pl-5">
                {plan.identical.map((id) => (
                  <li key={id}>{title(id)}</li>
                ))}
              </ul>
            </div>
          )}
          {plan.similar.map((group, number) => (
            <fieldset key={group[0]} className="flex flex-col gap-1 rounded-md border p-2">
              <legend className="px-1">Same codes, different details ({number + 1})</legend>
              {group.map((id) => {
                const found = entry(id);
                const lastOne = !dropped.has(id) && group.filter((g) => !dropped.has(g)).length === 1;
                return (
                  <label key={id} className="flex items-start gap-2">
                    <input
                      type="checkbox"
                      aria-label={`Delete ${title(id)}`}
                      checked={dropped.has(id)}
                      disabled={lastOne}
                      onChange={() => toggle(id)}
                    />
                    <span>
                      <span className="block font-medium">{title(id)}</span>
                      {found && (
                        <span className="block text-muted-foreground">
                          Changed {new Date(found.updated_at_ms).toLocaleString()}
                          {found.tags.length > 0 && ` · ${found.tags.join(", ")}`}
                          {found.notes !== "" && ` · ${found.notes}`}
                        </span>
                      )}
                    </span>
                  </label>
                );
              })}
              <p className="text-muted-foreground">All are kept unless you tick one to delete.</p>
            </fieldset>
          ))}
        </div>
      )}
      {problem && (
        <p role="alert" className="text-sm text-destructive">
          {problem}
        </p>
      )}
      <div className="flex gap-2">
        <Button disabled={busy || plan === null} onClick={() => void merge()}>
          Merge folders
        </Button>
        <Button variant="outline" disabled={busy} onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </section>
  );
}

function useChoices(folder: FolderView) {
  const api = useApi();
  const [others, setOthers] = useState<FolderView[]>([]);
  const [entries, setEntries] = useState<EntryView[]>([]);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    Promise.all([api.listFolders(), api.listEntries()]).then(
      ([folders, found]) => {
        if (!current) return;
        setOthers(folders.filter((other) => other.id !== folder.id));
        setEntries(found);
      },
      (error: unknown) => current && setProblem(describeError(error)),
    );
    return () => {
      current = false;
    };
  }, [api, folder.id]);

  return { others, entries, problem, setProblem };
}
