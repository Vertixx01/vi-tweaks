export const TOKEN_KEYS = [
  "bg", "bg-elevated", "surface", "surface-hover", "border", "border-strong",
  "fg", "fg-muted", "fg-subtle", "accent", "accent-fg", "ok", "warn", "danger",
] as const;

export type TokenKey = (typeof TOKEN_KEYS)[number];
export type TokenMap = Record<TokenKey, string>;

export interface ThemePreset {
  id: string;
  name: string;
  tagline: string;
  scheme: "dark" | "light";
  tokens: TokenMap;
}

export const THEME_PRESETS: ThemePreset[] = [
  {
    id: "ember",
    name: "Ember",
    tagline: "Dark volcanic charcoal & orange",
    scheme: "dark",
    tokens: {
      bg: "#0c0b0a", "bg-elevated": "#141210", surface: "#1c1917", "surface-hover": "#26221f",
      border: "#2a2522", "border-strong": "#433b35", fg: "#f5f2ee", "fg-muted": "#aba298",
      "fg-subtle": "#8c8279", accent: "#f97316", "accent-fg": "#140900",
      ok: "#4ade80", warn: "#fbbf24", danger: "#f87171",
    },
  },
  {
    id: "obsidian",
    name: "Obsidian",
    tagline: "Deep matte black",
    scheme: "dark",
    tokens: {
      bg: "#0c0c0c", "bg-elevated": "#121212", surface: "#181818", "surface-hover": "#222222",
      border: "#262626", "border-strong": "#3e3e3e", fg: "#f2f2f2", "fg-muted": "#a6a6a6",
      "fg-subtle": "#868686", accent: "#f5f5f5", "accent-fg": "#0c0c0c",
      ok: "#7fa68a", warn: "#bfa06c", danger: "#e06666",
    },
  },
  {
    id: "zinc",
    name: "Zinc",
    tagline: "Cool neutral dark",
    scheme: "dark",
    tokens: {
      bg: "#18181b", "bg-elevated": "#1f1f23", surface: "#27272c", "surface-hover": "#313138",
      border: "#32323a", "border-strong": "#4d4d59", fg: "#f4f4f6", "fg-muted": "#a5a5ae",
      "fg-subtle": "#888892", accent: "#f4f4f6", "accent-fg": "#18181b",
      ok: "#7ea68d", warn: "#c2a46e", danger: "#e07878",
    },
  },
  {
    id: "ink",
    name: "Ink",
    tagline: "Pure OLED black",
    scheme: "dark",
    tokens: {
      bg: "#000000", "bg-elevated": "#080808", surface: "#111111", "surface-hover": "#1b1b1b",
      border: "#202020", "border-strong": "#383838", fg: "#ededed", "fg-muted": "#a1a1a1",
      "fg-subtle": "#808080", accent: "#f97316", "accent-fg": "#140900",
      ok: "#4ade80", warn: "#fbbf24", danger: "#f87171",
    },
  },
  {
    id: "paper",
    name: "Paper",
    tagline: "Warm editorial white",
    scheme: "light",
    tokens: {
      bg: "#f7f6f3", "bg-elevated": "#fdfdfc", surface: "#efede8", "surface-hover": "#e5e2db",
      border: "#dedbd4", "border-strong": "#b5b0a6", fg: "#141413", "fg-muted": "#52504c",
      "fg-subtle": "#696660", accent: "#141413", "accent-fg": "#fdfdfc",
      ok: "#2d6a42", warn: "#8a5a0a", danger: "#9c2f2f",
    },
  },
  {
    id: "chalk",
    name: "Chalk",
    tagline: "Clean neutral light",
    scheme: "light",
    tokens: {
      bg: "#e6e6e4", "bg-elevated": "#f0f0ee", surface: "#dcdcd9", "surface-hover": "#d0d0cc",
      border: "#c4c4c0", "border-strong": "#92928d", fg: "#171717", "fg-muted": "#4a4a48",
      "fg-subtle": "#5d5d59", accent: "#1a1a1a", "accent-fg": "#f5f5f3",
      ok: "#2c613e", warn: "#7d5a12", danger: "#942b2b",
    },
  },
];

const STORAGE_KEY = "vitweaks-theme";

export interface StoredTheme {
  presetId: string;
  overrides: Partial<TokenMap>;
}

export function loadStoredTheme(): StoredTheme {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as StoredTheme;
      if (parsed && THEME_PRESETS.some((p) => p.id === parsed.presetId)) {
        return { presetId: parsed.presetId, overrides: parsed.overrides ?? {} };
      }
    }
  } catch { /* ignore */ }
  return { presetId: "ember", overrides: {} };
}

export function saveStoredTheme(theme: StoredTheme) {
  try { localStorage.setItem(STORAGE_KEY, JSON.stringify(theme)); } catch { /* ignore */ }
}

export function presetById(id: string): ThemePreset {
  return THEME_PRESETS.find((p) => p.id === id) ?? THEME_PRESETS[0];
}

export function applyTheme(presetId: string, overrides: Partial<TokenMap>) {
  const root = document.documentElement;
  root.dataset.theme = presetId;
  for (const key of TOKEN_KEYS) {
    const v = overrides[key];
    if (v) root.style.setProperty(`--${key}`, v);
    else root.style.removeProperty(`--${key}`);
  }
}

export function effectiveTokens(presetId: string, overrides: Partial<TokenMap>): TokenMap {
  const base = presetById(presetId).tokens;
  const out = {} as TokenMap;
  for (const key of TOKEN_KEYS) out[key] = overrides[key] ?? base[key];
  return out;
}

export function tokensToCss(presetId: string, overrides: Partial<TokenMap>): string {
  const tokens = effectiveTokens(presetId, overrides);
  const lines = TOKEN_KEYS.map((k) => `  --${k}: ${tokens[k]};`).join("\n");
  return `:root[data-theme="${presetId}"] {\n${lines}\n}`;
}

export function isValidHex(v: string): boolean {
  return /^#[0-9a-fA-F]{6}$/.test(v.trim());
}
