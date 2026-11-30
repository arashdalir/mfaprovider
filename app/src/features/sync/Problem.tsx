export function Problem({ text }: { text: string | null }) {
  return (
    text && (
      <p role="alert" className="text-sm text-destructive">
        {text}
      </p>
    )
  );
}
