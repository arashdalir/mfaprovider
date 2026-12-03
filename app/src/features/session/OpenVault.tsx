import { Download, Info, Menu, RefreshCw, Settings } from "lucide-react";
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
import { SyncIcon } from "@/features/sync/SyncIcon";
import { SyncScreen } from "@/features/sync/SyncScreen";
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
  | { kind: "folder"; folder: FolderView | null }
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
  const sync = useAutoSyncStatus();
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
        return <FolderForm folder={current.folder} onDone={backToList} onCancel={backToList} />;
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
        {sync?.auto.needs_attention && (
          <SyncIcon auto={sync.auto} onOpen={() => goTo({ kind: "sync" })} />
        )}
        <Button variant="outline" className={sync?.auto.needs_attention ? undefined : "ml-auto"} onClick={onLock}>
          Lock
        </Button>
      </div>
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
        onEdit={(entry, startWith) => setView({ kind: "edit", entry, startWith })}
        onEditFolder={(folder) => setView({ kind: "folder", folder })}
      />
    </div>
  );
}
