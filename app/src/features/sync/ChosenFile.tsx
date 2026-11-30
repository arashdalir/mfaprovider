export function ChosenFile({ file }: { file: string }) {
  return (
    <div className="text-sm">
      <p className="text-muted-foreground">Sync file</p>
      <p className="break-all font-mono">{file}</p>
    </div>
  );
}
