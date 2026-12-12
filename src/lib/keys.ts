/** Turns a key press into the name a build's key file uses. Browser key codes here are Windows' own virtual key codes. */
const CODES: Record<number, string> = {
  8: "Backspace", 9: "Tab", 13: "Enter", 16: "Shift", 17: "Ctrl", 18: "Alt", 20: "CapsLock", 27: "Esc", 32: "Space",
  33: "PageUp", 34: "PageDown", 35: "End", 36: "Home", 37: "Left", 38: "Up", 39: "Right", 40: "Down", 45: "Insert", 46: "Delete",
};
const hex = (code: number) => `0x${code.toString(16).toUpperCase().padStart(2, "0")}`;

/** The build's name for this key, or null when it does not know the key. */
export function keyName(code: number, accepted: string[]): string | null {
  const names = [
    CODES[code],
    (code >= 48 && code <= 57) || (code >= 65 && code <= 90) ? String.fromCharCode(code) : "",
    code >= 96 && code <= 105 ? `Num${code - 96}` : "",
    code >= 112 && code <= 123 ? `F${code - 111}` : "",
    code === 107 ? "NumAdd" : code === 109 ? "NumSubtract" : "",
    hex(code),
  ];
  for (const name of names) {
    const found = name && accepted.find((a) => a.toLowerCase() === name.toLowerCase());
    if (found) return found;
  }
  return null;
}
/** DOM mouse buttons count left, middle, right; the builds count left, right, middle. */
export const mouseName = (button: number) => ["Mouse1", "Mouse3", "Mouse2", "Mouse4", "Mouse5"][button] ?? "";

const SHOWN: Record<string, string> = {
  mouse1: "Left mouse", mouse2: "Right mouse", mouse3: "Middle mouse", mouse4: "Mouse back", mouse5: "Mouse forward", wheelup: "Wheel up", wheeldown: "Wheel down",
  esc: "Esc", enter: "Enter", tab: "Tab", space: "Space", backspace: "Backspace", capslock: "Caps Lock", shift: "Shift", ctrl: "Ctrl", alt: "Alt",
  lshift: "Left Shift", rshift: "Right Shift", lctrl: "Left Ctrl", rctrl: "Right Ctrl", lalt: "Left Alt", ralt: "Right Alt",
  up: "Arrow up", down: "Arrow down", left: "Arrow left", right: "Arrow right", pageup: "Page Up", pagedown: "Page Down", home: "Home", end: "End", insert: "Insert", delete: "Delete",
  numadd: "Numpad +", numsubtract: "Numpad -", "0x6a": "Numpad *", "0x6b": "Numpad +", "0x6d": "Numpad -", "0x6e": "Numpad .", "0x6f": "Numpad /",
  "0xba": ";", "0xbb": "=", "0xbc": ",", "0xbd": "-", "0xbe": ".", "0xbf": "/", "0xc0": "`", "0xdb": "[", "0xdc": "\\", "0xdd": "]", "0xde": "'",
};
export const keyText = (name: string) => SHOWN[name.toLowerCase()] ?? name.replace(/^num(\d)$/i, "Numpad $1");
