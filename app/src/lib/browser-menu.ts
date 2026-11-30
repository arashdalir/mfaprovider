import { isDesktop } from "./platform";

const TEXT_INPUT_TYPES = new Set(["text", "password", "search", "number", "email", "url", "tel"]);

/**
 * Stops the webview from showing a web browser's menu (print, save, reload…) in `target`. Text
 * boxes keep it, because pasting needs it (ADR-0022), except password boxes on a desktop
 * (ADR-0023). Returns a function that undoes this.
 */
export function suppressBrowserMenu(target: Document): () => void {
  const suppress = (event: Event) => {
    if (!keepsMenu(event.target)) {
      event.preventDefault();
    }
  };
  target.addEventListener("contextmenu", suppress);
  return () => target.removeEventListener("contextmenu", suppress);
}

function keepsMenu(element: EventTarget | null): boolean {
  return isTextBox(element) && !(isDesktop() && isPasswordBox(element));
}

/** A box can hide what it holds without being for a password; `data-keeps-menu` marks those. */
function isPasswordBox(element: EventTarget | null): boolean {
  return (
    element instanceof HTMLInputElement &&
    (element.type === "password" || element.hasAttribute("data-password-box")) &&
    !element.hasAttribute("data-keeps-menu")
  );
}

function isTextBox(element: EventTarget | null): boolean {
  if (element instanceof HTMLTextAreaElement) {
    return !element.disabled;
  }
  return (
    element instanceof HTMLInputElement && !element.disabled && TEXT_INPUT_TYPES.has(element.type)
  );
}
