import { Eye, EyeOff } from "lucide-react";
import { useState, type ComponentProps } from "react";

import { Input } from "@/components/ui/input";
import { useApi } from "@/ipc/api-context";

type Props = Omit<ComponentProps<"input">, "type" | "value"> & { value: string };

/**
 * A password box with an eye button (ADR-0023). Focusing it may bring up a password manager's
 * own screen on a phone, so the shell is told to expect that trip (ADR-0028).
 */
export function PasswordInput({ value, disabled, ...props }: Props) {
  const api = useApi();
  const [shown, setShown] = useShownUntilEmptied(value);
  const toggleLabel = shown ? "Hide password" : "Show password";
  const Icon = shown ? EyeOff : Eye;

  return (
    <div className="relative">
      <Input
        {...props}
        onFocus={(event) => {
          void api.expectSystemScreen();
          props.onFocus?.(event);
        }}
        type={shown ? "text" : "password"}
        data-password-box
        value={value}
        disabled={disabled}
        autoCapitalize="none"
        spellCheck={false}
        className="pr-9"
      />
      <button
        type="button"
        aria-label={toggleLabel}
        disabled={disabled}
        onClick={() => setShown(!shown)}
        className="absolute inset-y-0 right-0 flex w-9 items-center justify-center rounded-r-lg text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 disabled:opacity-50"
      >
        <Icon className="size-4" aria-hidden />
      </button>
    </div>
  );
}

function useShownUntilEmptied(value: string) {
  const [shown, setShown] = useState(false);
  const [previous, setPrevious] = useState(value);
  if (value !== previous) {
    setPrevious(value);
    if (value === "") {
      setShown(false);
    }
  }
  return [shown, setShown] as const;
}
