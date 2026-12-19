const MODIFIERS = new Set(["Control", "Alt", "Shift", "Meta", "OS", "AltGraph"]);

export type KeyEventLike = {
  key: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
};

export function eventToAccelerator(event: KeyEventLike): string | null {
  if (event.key === "Escape" || MODIFIERS.has(event.key)) return null;
  const key = normalizeKey(event.key);
  if (!key) return null;
  const parts: string[] = [];
  if (event.ctrlKey) parts.push("Ctrl");
  if (event.altKey) parts.push("Alt");
  if (event.shiftKey) parts.push("Shift");
  if (event.metaKey) parts.push("Win");
  parts.push(key);
  return parts.join("+");
}

function normalizeKey(key: string): string | null {
  if (key === " ") return "Space";
  if (key.length === 1) return key.toUpperCase();
  if (/^F\d{1,2}$/.test(key)) return key;
  if (key.startsWith("Arrow")) return key.replace("Arrow", "");
  if (key === "Unidentified") return null;
  return key;
}
