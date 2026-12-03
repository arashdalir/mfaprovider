import { Download, Info, Lock, Menu, RefreshCw, Settings } from "lucide-react";
import { useEffect, useState } from "react";

import { BackButton } from "@/components/BackButton";
import { AboutScreen } from "@/features/about/AboutScreen";
import { Button } from "@/components/ui/button";
import { AddAccountScreen } from "@/features/entries/AddAccountScreen";
import { EntryForm, type StartWith } from "@/features/entries/EntryForm";
import { EntryList } from "@/features/entries/EntryList";
import { FolderForm } from "@/features/folders/FolderForm";
import { ImportScreen } from "@/features/import/ImportScreen";
import { SideMenu } from "@/features/menu/SideMenu";
import { SettingsScreen } from "@/features/settings/SettingsScreen";
import { idleLockSeconds, loadSettings } from "@/features/settings/settings";
import { PullToSync } from "@/features/sync/PullToSync";
import { SyncIcon } from "@/features/sync/SyncIcon";
import { SyncScreen } from "@/features/sync/SyncScreen";
import { useUnlockLook } from "@/features/sync/useUnlockLook";
import { useAutoSyncStatus } from "@/features/sync/useAutoSyncStatus";
import type { Theme } from "@/features/theme/theme";
import { useApi } from "@/ipc/api-context";
import { useBack } from "@/lib/use-back";
import type { EntryView } from "@/ipc/client";
import type { FolderView } from "@/ipc/generated/FolderView";

import { useActivityReporter } from "./useActivityReporter";

type View =
  | { kind: "list" }
  | { kind: "add" }
  | { kind: "edit"; entry: EntryView; startWith?: StartWith }
  | { kind: "folder"; folder: FolderView | null; startMerging?: boolean }
  | { kind: "import" }
  | { kind: "about" }
  | { kind: "sync" }
  | { kind: "settings" };

export function OpenVault({
  onLock,
  theme,
  onThemeChange,
}: {
  onLock: () => void;
  theme: Theme;
  onThemeChange: (theme: Theme) => void;
}) {
  const api = useApi();
  useActivityReporter();
  const [view, setView] = useState<View>({ kind: "list" });
  const [menuOpen, setMenuOpen] = useState(false);
  // Kept here so that it survives the edit screens, which replace the list.
  const openFolder = useState<string | null>(null);
  const sync = useAutoSyncStatus();
  const changesArrived = useUnlockLook();
  const [noticeSeen, setNoticeSeen] = useState(false);
  const backToList = () => setView({ kind: "list" });
  const goTo = (next: View) => {
    setMenuOpen(false);
    setView(next);
  };
  useBack(view.kind === "list" ? null : backToList);

  // The core forgets the chosen idle time when the app restarts; tell it again once unlocked.
  useEffect(() => {
    void api.setIdleLock(idleLockSeconds(loadSettings())).catch(() => undefined);
  }, [api]);

  function subScreen(current: Exclude<View, { kind: "list" }>) {
    switch (current.kind) {
      case "folder":
        return (
          <FolderForm
            folder={current.folder}
            startMerging={current.startMerging}
            onDone={backToList}
            onCancel={backToList}
          />
        );
      case "about":
        return <AboutScreen />;
      case "import":
        return <ImportScreen onClose={backToList} />;
      case "sync":
        return <SyncScreen onClose={backToList} />;
      case "settings":
        return <SettingsScreen theme={theme} onThemeChange={onThemeChange} onClose={backToList} />;
      case "add":
        return <AddAccountScreen onDone={backToList} onCancel={backToList} />;
      case "edit":
        return (
          <EntryForm
            key={current.entry.id}
            entry={current.entry}
            startWith={current.startWith}
            onDone={backToList}
            onCancel={backToList}
          />
        );
    }
  }

  if (view.kind !== "list") {
    return (
      <div className="flex flex-col gap-2">
        <BackButton />
        {subScreen(view)}
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center gap-2">
        <Button variant="outline" size="icon" aria-label="Menu" onClick={() => setMenuOpen(true)}>
          <Menu />
        </Button>
        <Button onClick={() => setView({ kind: "add" })}>Add account</Button>
        {sync?.enabled && (
          <SyncIcon auto={sync.auto} onOpen={() => goTo({ kind: "sync" })} />
        )}
        <Button
          variant="outline"
          size="icon"
          className={sync?.enabled ? undefined : "ml-auto"}
          aria-label="Lock"
          title="Lock"
          onClick={onLock}
        >
          <Lock />
        </Button>
      </div>
      <PullToSync enabled={sync?.enabled === true && !menuOpen} />
      {changesArrived && !noticeSeen && (
        <div role="status" aria-label="Sync notice" className="flex flex-wrap items-center gap-2 rounded-md border p-3 text-sm">
          <span>Changes from another device arrived.</span>
          <Button size="sm" variant="outline" onClick={() => goTo({ kind: "sync" })}>
            See sync
          </Button>
          <Button size="sm" variant="outline" onClick={() => setNoticeSeen(true)}>
            Dismiss
          </Button>
        </div>
      )}
      {menuOpen && (
        <SideMenu
          onClose={() => setMenuOpen(false)}
          items={[
            { label: "Import", icon: Download, onSelect: () => goTo({ kind: "import" }) },
            { label: "Sync", icon: RefreshCw, onSelect: () => goTo({ kind: "sync" }) },
            { label: "Settings", icon: Settings, onSelect: () => goTo({ kind: "settings" }) },
            { label: "About", icon: Info, onSelect: () => goTo({ kind: "about" }) },
          ]}
        />
      )}
      <EntryList
        openFolder={openFolder}
        onEdit={(entry, startWith) => setView({ kind: "edit", entry, startWith })}
        onEditFolder={(folder, startMerging) => setView({ kind: "folder", folder, startMerging })}
      />
    </div>
  );
}
