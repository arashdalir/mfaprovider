/** Phones and tablets, where long press is the system's way to paste, are told apart by user agent. */
export function isDesktop(): boolean {
  return !/Android|iPhone|iPad/.test(window.navigator.userAgent);
}
