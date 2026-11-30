import { cn } from "cn";
import { useEffect, useState } from "react";

import { useApi } from "@/ipc/api-context";
import type { PasswordStrengthView } from "@/ipc/generated/PasswordStrengthView";

/** Waits for a pause in typing, so that fewer copies of the password cross to the core. */
const TYPING_PAUSE_MS = 150;

const WORDS = ["Very weak", "Weak", "Fair", "Good", "Strong"];
const GOOD_SCORE = 3;

/** How hard a password being chosen is to guess. It advises and refuses nothing (ADR-0024). */
export function PasswordStrengthMeter({ password }: { password: string }) {
  const rating = useRating(password);

  return (
    <div role="status" className="flex flex-col gap-1 text-sm">
      {rating && <Rating rating={rating} />}
    </div>
  );
}

function Rating({ rating: { score, warning } }: { rating: PasswordStrengthView }) {
  const good = score >= GOOD_SCORE;
  return (
    <>
      <div className="flex gap-1" aria-hidden>
        {WORDS.slice(1).map((word, step) => (
          <span
            key={word}
            className={cn(
              "h-1.5 flex-1 rounded-full bg-muted",
              step < Math.max(score, 1) && (good ? "bg-primary" : "bg-destructive"),
            )}
          />
        ))}
      </div>
      <p>Strength: {WORDS[score]}</p>
      {warning && <p className="text-muted-foreground">{warning}</p>}
      {!good && (
        <p className="text-muted-foreground">
          Several unrelated words are strong and easier to remember than symbols.
        </p>
      )}
    </>
  );
}

function useRating(password: string): PasswordStrengthView | null {
  const api = useApi();
  const [rating, setRating] = useState<PasswordStrengthView | null>(null);

  // Dropped at once, so that the next password never shows an earlier one's rating.
  if (password === "" && rating !== null) {
    setRating(null);
  }

  useEffect(() => {
    if (password === "") {
      return;
    }
    let outdated = false;
    const pause = setTimeout(() => {
      api.ratePassword(password).then(
        (answer) => !outdated && setRating(answer),
        () => !outdated && setRating(null),
      );
    }, TYPING_PAUSE_MS);
    return () => {
      outdated = true;
      clearTimeout(pause);
    };
  }, [api, password]);

  return rating;
}
