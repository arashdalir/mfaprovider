import type { RevealedSyncSecret } from "@/ipc/generated/RevealedSyncSecret";
import { svgSource } from "@/lib/svg-source";

/** What the recovery sheet holds: the sync secret, as text and as a QR code. */
export function SyncSecretSheet({ secret }: { secret: RevealedSyncSecret }) {
  return (
    <div className="flex flex-col gap-2 rounded-md border p-3">
      <code aria-label="Sync secret" className="break-all font-mono text-lg">
        {secret.sync_secret_text}
      </code>
      {secret.qr_svg !== null && (
        <img
          alt="QR code of the sync secret"
          src={svgSource(secret.qr_svg)}
          className="size-56 self-center rounded-md bg-white"
        />
      )}
      <p className="text-sm text-muted-foreground">
        It holds no password. Keep it offline and apart from the sync password. If you lose all your
        devices and this secret, nobody can open the sync file.
      </p>
    </div>
  );
}
