import { useState } from "react";
import {
  THEME_PRESETS, effectiveTokens, isValidHex, tokensToCss,
  type TokenKey, type TokenMap,
} from "../theme";
import { I } from "./icons";

interface PaletteStudioProps {
  open: boolean;
  presetId: string;
  overrides: Partial<TokenMap>;
  onPreset: (id: string) => void;
  onOverride: (key: TokenKey, hex: string) => void;
  onResetOverrides: () => void;
  onClose: () => void;
  onNotify: (msg: string, isErr?: boolean) => void;
}

const TOKEN_GROUPS: { title: string; keys: TokenKey[] }[] = [
  { title: "Core", keys: ["bg", "surface", "fg", "accent"] },
  { title: "Detail", keys: ["bg-elevated", "surface-hover", "border", "border-strong", "fg-muted", "fg-subtle", "accent-fg", "ok", "warn", "danger"] },
];

export function PaletteStudio(p: PaletteStudioProps) {
  const [hexDraft, setHexDraft] = useState<Record<string, string>>({});
  if (!p.open) return null;
  const tokens = effectiveTokens(p.presetId, p.overrides);
  const dirty = Object.keys(p.overrides).length > 0;

  async function copyCss() {
    try {
      await navigator.clipboard.writeText(tokensToCss(p.presetId, p.overrides));
      p.onNotify("Theme CSS tokens copied to clipboard.");
    } catch {
      p.onNotify("Clipboard unavailable in this context.", true);
    }
  }

  return (
    <>
      <div className="drawer-backdrop" role="presentation" onClick={p.onClose} />
      <aside className="palette-drawer" role="dialog" aria-modal="true" aria-label="Palette Studio">
        <div className="drawer-head">
          <span className="drawer-title">{I.droplet({ width: 16, height: 16 })} Palette Studio</span>
          <button type="button" className="btn btn-sm" onClick={p.onClose} aria-label="Close Palette Studio">{I.x({ width: 14, height: 14 })}</button>
        </div>

        <div className="drawer-body">
          <h3 className="drawer-sec">Presets</h3>
          <div className="preset-grid">
            {THEME_PRESETS.map((preset) => (
              <button
                key={preset.id}
                type="button"
                className={`preset-card ${preset.id === p.presetId && !dirty ? "preset-active" : ""}`}
                onClick={() => p.onPreset(preset.id)}
                aria-pressed={preset.id === p.presetId}
              >
                <span className="preset-swatches" aria-hidden="true">
                  <span style={{ background: preset.tokens.bg }} />
                  <span style={{ background: preset.tokens.surface }} />
                  <span style={{ background: preset.tokens.accent }} />
                  <span style={{ background: preset.tokens.fg }} />
                </span>
                <span className="preset-name">{preset.name}</span>
                <span className="preset-tag">{preset.tagline}</span>
              </button>
            ))}
          </div>

          {TOKEN_GROUPS.map((group) => (
            <div key={group.title}>
              <h3 className="drawer-sec">{group.title} tokens</h3>
              <div className="token-list">
                {group.keys.map((key) => {
                  const value = tokens[key];
                  const overridden = key in p.overrides;
                  return (
                    <div key={key} className="token-row">
                      <input
                        type="color"
                        className="token-swatch"
                        value={value}
                        aria-label={`${key} color picker`}
                        onChange={(e) => p.onOverride(key, e.target.value)}
                      />
                      <div className="token-meta">
                        <span className="mono token-key">--{key}</span>
                        {overridden && <span className="tag tag-accent">custom</span>}
                      </div>
                      <input
                        type="text"
                        className="token-hex mono"
                        value={hexDraft[key] ?? value}
                        aria-label={`${key} hex value`}
                        spellCheck={false}
                        onChange={(e) => setHexDraft((d) => ({ ...d, [key]: e.target.value }))}
                        onBlur={(e) => {
                          const v = e.target.value.trim();
                          if (isValidHex(v)) p.onOverride(key, v.toLowerCase());
                          setHexDraft((d) => { const n = { ...d }; delete n[key]; return n; });
                        }}
                      />
                    </div>
                  );
                })}
              </div>
            </div>
          ))}
          <p className="hint-line">Every control in VI Tweaks inherits from these 14 tokens, so any edit re-skins the whole app instantly. Danger and OK stay distinct colors in every preset, including the monochrome ones.</p>
        </div>

        <div className="drawer-foot btn-row">
          <button type="button" className="btn btn-sm" disabled={!dirty} onClick={p.onResetOverrides}>Reset custom</button>
          <button type="button" className="btn btn-sm btn-primary" onClick={() => void copyCss()}>Copy CSS tokens</button>
        </div>
      </aside>
    </>
  );
}
