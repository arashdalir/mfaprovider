import { useEffect, useState, type FormEvent } from "react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import type { FolderView } from "@/ipc/generated/FolderView";
import { useApi } from "@/ipc/api-context";
import type {
  DraftView,
  DuplicateView,
  EntryView,
  OtpTypeView,
  ParamSpecView,
} from "@/ipc/client";
import { describeError } from "@/ipc/error-message";

import { RevealSecret } from "./RevealSecret";
import {
  blankValues,
  defaultParams,
  formProblem,
  toChangesRequest,
  toDraftEdits,
  toNewEntryRequest,
  valuesOf,
  valuesOfDraft,
  type FormValues,
} from "./form-model";
import { typeLabel } from "./type-labels";

/** An action of an existing account that the editor can open with. */
export type StartWith = "delete" | "reveal";

interface EntryFormProps {
  /** The account to edit; absent when adding. */
  entry?: EntryView;
  /** An account read from a link or QR code: its secret is already held by the core. */
  draft?: DraftView;
  startWith?: StartWith;
  onDone: () => void;
  onCancel: () => void;
}

/** Add or edit one account. Parameter fields come from the type's schema (see the core). */
export function EntryForm(props: EntryFormProps) {
  const api = useApi();
  const [types, setTypes] = useState<OtpTypeView[] | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .listOtpTypes()
      .then((list) => !cancelled && setTypes(list))
      .catch((error: unknown) => !cancelled && setLoadError(describeError(error)));
    return () => {
      cancelled = true;
    };
  }, [api]);

  if (types === null) {
    return loadError ? (
      <p role="alert" className="text-destructive">
        {loadError}
      </p>
    ) : (
      <p className="text-muted-foreground">Loading…</p>
    );
  }
  return <FormBody {...props} types={types} />;
}

function FormBody({
  entry,
  draft,
  startWith,
  types,
  onDone,
  onCancel,
}: EntryFormProps & { types: OtpTypeView[] }) {
  const api = useApi();
  const adding = entry === undefined;
  const baseline = entry
    ? valuesOf(entry, types)
    : draft
      ? valuesOfDraft(draft, types)
      : blankValues(types);
  const [values, setValues] = useState<FormValues>(baseline);
  const [showSecret, setShowSecret] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmingDelete, setConfirmingDelete] = useState(startWith === "delete");
  const [duplicate, setDuplicate] = useState<DuplicateView | null>(null);
  const [folderId, setFolderId] = useState<string | null>(entry?.folder_id ?? null);

  useEffect(() => {
    if (!draft) {
      return;
    }
    let cancelled = false;
    api
      .checkDraftDuplicate(draft.draft_id, toDraftEdits(valuesOfDraft(draft, types)))
      .then((found) => !cancelled && setDuplicate(found))
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [api, draft, types]);

  const type = types.find((candidate) => candidate.id === values.otpType);
  const supported = type !== undefined;

  function change(patch: Partial<FormValues>) {
    setValues((current) => ({ ...current, ...patch }));
    setDuplicate(null);
  }

  async function perform(action: () => Promise<unknown>) {
    setBusy(true);
    try {
      await action();
      onDone();
    } catch (error) {
      setProblem(describeError(error));
      setBusy(false);
    }
  }

  async function addUnlessDuplicate(): Promise<void> {
    setBusy(true);
    try {
      const found = draft
        ? await api.checkDraftDuplicate(draft.draft_id, toDraftEdits(values))
        : await api.checkDuplicate(toNewEntryRequest(values));
      if (found) {
        setDuplicate(found);
        setBusy(false);
        return;
      }
    } catch (error) {
      setProblem(describeError(error));
      setBusy(false);
      return;
    }
    await perform(() =>
      draft ? api.addDraft(draft.draft_id, toDraftEdits(values)) : api.addEntry(toNewEntryRequest(values)),
    );
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    const found = formProblem(values, type, adding && !draft);
    setProblem(found);
    if (found) {
      return;
    }
    if (entry) {
      void perform(async () => {
        await api.editEntry(entry.id, toChangesRequest(baseline, values, supported));
        if (folderId !== entry.folder_id) {
          await api.putEntryInFolder(entry.id, folderId);
        }
      });
    } else if (duplicate === null) {
      void addUnlessDuplicate();
    } else {
      void perform(() =>
        draft ? api.addDraft(draft.draft_id, toDraftEdits(values)) : api.addEntry(toNewEntryRequest(values)),
      );
    }
  }

  return (
    <div className="flex flex-col gap-4">
      <form noValidate className="flex flex-col gap-4" onSubmit={submit} aria-label={adding ? "Add account" : "Edit account"}>
        <h2 className="text-lg font-semibold">{adding ? "Add account" : "Edit account"}</h2>

        {adding && !draft ? (
          <div className="flex flex-col gap-2">
            <Label htmlFor="otp-type">Type</Label>
            <select
              id="otp-type"
              className="rounded-md border bg-background px-2 py-2"
              value={values.otpType}
              onChange={(event) =>
                change({
                  otpType: event.target.value,
                  params: defaultParams(types.find((t) => t.id === event.target.value)),
                })
              }
            >
              {types.map((candidate) => (
                <option key={candidate.id} value={candidate.id}>
                  {typeLabel(candidate.id)}
                </option>
              ))}
            </select>
          </div>
        ) : (
          <p className="text-sm text-muted-foreground">Type: {typeLabel(values.otpType)}</p>
        )}

        {entry && <FolderPicker value={folderId} onChange={setFolderId} />}

        <TextField id="issuer" label="Issuer" value={values.issuer} onChange={(issuer) => change({ issuer })} />
        <TextField id="account" label="Account" value={values.account} onChange={(account) => change({ account })} />

        {draft ? (
          <p className="text-sm text-muted-foreground">
            The secret key was read from the link or QR code. It stays inside the app and is not
            shown here.
          </p>
        ) : (
          <div className="flex flex-col gap-2">
            <Label htmlFor="secret">
              {adding ? "Secret key" : "New secret key (leave empty to keep the current one)"}
            </Label>
            <div className="flex gap-2">
              <Input
                id="secret"
                type={showSecret ? "text" : "password"}
                data-keeps-menu
                autoComplete="off"
                spellCheck={false}
                value={values.secret}
                onChange={(event) => change({ secret: event.target.value })}
              />
              <Button type="button" variant="outline" onClick={() => setShowSecret((shown) => !shown)}>
                {showSecret ? "Hide" : "Show"}
              </Button>
            </div>
          </div>
        )}

        {supported ? (
          (type?.params ?? []).map((spec) => (
            <ParamField
              key={`${values.otpType}-${spec.name}`}
              spec={spec}
              value={values.params[spec.name] ?? spec.default}
              onChange={(value) => change({ params: { ...values.params, [spec.name]: value } })}
            />
          ))
        ) : (
          <p className="text-sm">
            This type is not supported by this version, so only its name, tags and notes can change.
          </p>
        )}

        <TextField id="tags" label="Tags (comma-separated)" value={values.tags} onChange={(tags) => change({ tags })} />
        <div className="flex flex-col gap-2">
          <Label htmlFor="notes">Notes</Label>
          <textarea
            id="notes"
            autoComplete="off"
            className="min-h-20 rounded-md border bg-background px-3 py-2 text-sm"
            value={values.notes}
            onChange={(event) => change({ notes: event.target.value })}
          />
        </div>

        {adding && duplicate && <DuplicateNotice duplicate={duplicate} />}

        {problem && (
          <p role="alert" className="text-sm text-destructive">
            {problem}
          </p>
        )}

        <div className="flex flex-wrap gap-2">
          <Button type="submit" disabled={busy}>
            {adding ? (duplicate ? "Add anyway" : "Add") : "Save"}
          </Button>
          <Button type="button" variant="outline" onClick={onCancel} disabled={busy}>
            Cancel
          </Button>
          {entry && !confirmingDelete && (
            <Button type="button" variant="destructive" className="ml-auto" onClick={() => setConfirmingDelete(true)}>
              Delete…
            </Button>
          )}
        </div>

        {entry && confirmingDelete && (
          <div role="alertdialog" aria-label="Confirm delete" className="flex flex-col gap-2 rounded-md border border-destructive p-3">
            <p className="text-sm">
              Delete {entry.issuer} · {entry.account}? Its secret is removed from this vault. This
              cannot be undone.
            </p>
            <div className="flex gap-2">
              <Button
                type="button"
                variant="destructive"
                disabled={busy}
                onClick={() => void perform(() => api.deleteEntry(entry.id))}
              >
                Delete permanently
              </Button>
              <Button
              type="button"
              variant="outline"
              autoFocus
              onClick={() => setConfirmingDelete(false)}
            >
                Keep
              </Button>
            </div>
          </div>
        )}
      </form>
      {entry && <RevealSecret entryId={entry.id} startAsking={startWith === "reveal"} />}
    </div>
  );
}

/** Which folder the account is in. Not shown while there is no folder to choose. */
function FolderPicker({
  value,
  onChange,
}: {
  value: string | null;
  onChange: (folderId: string | null) => void;
}) {
  const api = useApi();
  const [folders, setFolders] = useState<FolderView[]>([]);
  useEffect(() => {
    let cancelled = false;
    api
      .listFolders()
      .then((found) => !cancelled && setFolders(found))
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [api]);

  if (folders.length === 0) {
    return null;
  }
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor="folder">Folder</Label>
      <select
        id="folder"
        className="rounded-md border bg-background px-2 py-2"
        value={value ?? ""}
        onChange={(event) => onChange(event.target.value === "" ? null : event.target.value)}
      >
        <option value="">No folder</option>
        {folders.map((folder) => (
          <option key={folder.id} value={folder.id}>
            {folder.name}
          </option>
        ))}
      </select>
    </div>
  );
}

function TextField({
  id,
  label,
  value,
  onChange,
}: {
  id: string;
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={id}>{label}</Label>
      <Input id={id} autoComplete="off" value={value} onChange={(event) => onChange(event.target.value)} />
    </div>
  );
}

function ParamField({
  spec,
  value,
  onChange,
}: {
  spec: ParamSpecView;
  value: string;
  onChange: (value: string) => void;
}) {
  const id = `param-${spec.name}`;
  const label = spec.name.charAt(0).toUpperCase() + spec.name.slice(1);
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={id}>{label}</Label>
      {spec.kind.kind === "choice" ? (
        <select
          id={id}
          className="rounded-md border bg-background px-2 py-2"
          value={value}
          onChange={(event) => onChange(event.target.value)}
        >
          {spec.kind.choices.map((choice) => (
            <option key={choice} value={choice}>
              {choice}
            </option>
          ))}
        </select>
      ) : (
        <Input
          id={id}
          autoComplete="off"
          type="number"
          inputMode="numeric"
          min={spec.kind.min}
          max={spec.kind.max}
          value={value}
          onChange={(event) => onChange(event.target.value)}
        />
      )}
    </div>
  );
}

const DUPLICATE_TEXT: Record<DuplicateView["kind"], (name: string) => string> = {
  same_account: (name) => `This account is already in your vault: ${name}.`,
  same_name_other_key: (name) =>
    `An account named ${name} is already in your vault, with a different secret key.`,
  same_key_other_name: (name) =>
    `This secret key is already in your vault under another name: ${name}. It is probably the same account.`,
};

function DuplicateNotice({ duplicate }: { duplicate: DuplicateView }) {
  return (
    <p
      role="status"
      className="rounded-md border border-amber-500 bg-amber-500/10 p-3 text-sm"
    >
      {DUPLICATE_TEXT[duplicate.kind](duplicate.matches)} Press “Add anyway” to add it as well.
    </p>
  );
}
