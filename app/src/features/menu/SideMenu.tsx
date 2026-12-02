import type { LucideIcon } from "lucide-react";
import { useEffect, useRef } from "react";

import { Button } from "@/components/ui/button";
import { useBack } from "@/lib/use-back";

export interface MenuItem {
  label: string;
  icon: LucideIcon;
  onSelect: () => void;
}

/** A panel from the side with the app's features. Escape, the back button and a tap outside close it. */
export function SideMenu({ items, onClose }: { items: MenuItem[]; onClose: () => void }) {
  const first = useRef<HTMLButtonElement>(null);
  useBack(onClose);
  useEffect(() => {
    first.current?.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        onClose();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className="fixed inset-0 z-50 flex">
      <nav
        aria-label="Menu"
        className="flex h-full w-72 max-w-[80vw] flex-col gap-1 border-r bg-background p-3 shadow-lg"
      >
        <p className="px-2 py-3 text-lg font-semibold">mfa-provider</p>
        {items.map(({ label, icon: Icon, onSelect }, index) => (
          <Button
            key={label}
            ref={index === 0 ? first : undefined}
            variant="ghost"
            className="justify-start gap-3"
            onClick={onSelect}
          >
            <Icon aria-hidden />
            {label}
          </Button>
        ))}
      </nav>
      <button
        type="button"
        aria-label="Close menu"
        className="flex-1 bg-black/40"
        onClick={onClose}
      />
    </div>
  );
}
