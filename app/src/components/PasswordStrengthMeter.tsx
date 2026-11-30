import { cn } from "cn";
import { useEffect, useState } from "react";

import { useApi } from "@/ipc/api-context";
import type { PasswordStrengthView } from "@/ipc/generated/PasswordStrengthView";

/** Waits for a pause in typing, so that fewer copies of the password cross to the core. */
const TYPING_PAUSE_MS = 150;

const WORDS = ["Very weak", "Weak", "Fair", "Good", "Strong"];
/** The core refuses less (ADR-0024); this only says so early. */
const NEEDED_SCORE = 2;
const GOOD_SCORE = 3;

/** How hard a password being chosen is to guess (ADR-0024). */
export function PasswordStrengthMeter({ password }: { password: string }) {
  const rating = useRating(password);

  return (
    <div role="status" className="flex flex-col gap-1 text-sm">
      {rating && <Rating rating={rating} />}
    </div>
  );
}

function Rating({ rating: { score, warning } }: { rating: PasswordStrengthView }) {
  const enough = score >= NEEDED_SCORE;
  return (
    <>
      <div className="flex gap-1" aria-hidden>
        {WORDS.slice(1).map((word, step) => (
          <span
            key={word}
            className={cn(
              "h-1.5 flex-1 rounded-full bg-muted",
              step < Math.max(score, 1) && (enough ? "bg-primary" : "bg-destructive"),
            )}
          />
        ))}
      </div>
      <p>Strength: {WORDS[score]}</p>
      {!enough && <p className="text-destructive">Not enough: at least Fair is needed.</p>}
      {warning && <p className="text-muted-foreground">{warning}</p>}
      {score < GOOD_SCORE && (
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
