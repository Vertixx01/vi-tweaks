/** The shared controls. Pages build on these and nothing else, so behaviour and looks stay the same everywhere. */
import { Check, ChevronDown, CircleAlert, CircleCheck, Info, Search, TriangleAlert, type LucideIcon } from "lucide-react";
import { ContextMenu as CM, DropdownMenu as DM, RadioGroup, Select as S, Slider as Sl, Switch as Sw, Tooltip as T } from "radix-ui";
import { forwardRef, useEffect, useId, useState, type ButtonHTMLAttributes, type ReactNode } from "react";
import type { Origin, Sourced } from "@/lib/types";

const cx = (...c: (string | false | null | undefined)[]) => c.filter(Boolean).join(" ");

export function Tip({ text, children }: { text: ReactNode; children: ReactNode }) {
  if (!text) return <>{children}</>;
  return (
    <T.Root>
      <T.Trigger asChild>{children}</T.Trigger>
      <T.Portal>
        <T.Content className="tooltip" sideOffset={6} collisionPadding={8}>{text}</T.Content>
      </T.Portal>
    </T.Root>
  );
}

interface ButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "disabled"> {
  kind?: "default" | "primary" | "quiet" | "danger" | "danger-solid";
  icon?: LucideIcon;
  small?: boolean;
  busy?: boolean;
  /** Why it cannot be used right now. Shown as a tooltip, so a dead button is never a mystery. */
  blocked?: string | false | null;
}
export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { kind = "default", icon: Icon, small, busy, blocked, className, children, onClick, ...rest }, ref,
) {
  const off = busy || !!blocked;
  const button = (
    <button
      ref={ref} type="button" aria-disabled={off || undefined} aria-busy={busy || undefined}
      className={cx("btn", kind === "danger-solid" ? "danger solid" : kind !== "default" && kind, small && "s", !children && "icon", className)}
      onClick={off ? undefined : onClick} {...rest}
    >
      {busy ? <span className="spin" /> : Icon && <Icon aria-hidden />}
      {children}
    </button>
  );
  return blocked ? <Tip text={blocked}><span tabIndex={0}>{button}</span></Tip> : button;
});

export function IconButton({ label, ...rest }: { label: string } & ButtonProps) {
  return <Tip text={label}><Button aria-label={label} kind="quiet" {...rest} /></Tip>;
}

export function Switch({ on, change, label, disabled }: { on: boolean; change: (v: boolean) => void; label: string; disabled?: boolean }) {
  return <Sw.Root className="switch" checked={on} onCheckedChange={change} aria-label={label} disabled={disabled}><Sw.Thumb asChild><span /></Sw.Thumb></Sw.Root>;
}

export interface Choice { value: string; label: string; hint?: string }
export function Select({ value, choices, change, label, changed, disabled }: {
  value: string; choices: Choice[]; change: (v: string) => void; label: string; changed?: boolean; disabled?: boolean;
}) {
  // An unknown current value is still shown, so the control never misreports what is set.
  const all = choices.some((c) => c.value === value) ? choices : [{ value, label: value }, ...choices];
  return (
    <S.Root value={value} onValueChange={change} disabled={disabled}>
      <S.Trigger className={cx("select", changed && "changed")} aria-label={label}><S.Value /><S.Icon><ChevronDown /></S.Icon></S.Trigger>
      <S.Portal>
        <S.Content className="menu" position="popper" sideOffset={4}>
          <S.Viewport>
            {all.map((c) => (
              <S.Item key={c.value} value={c.value} className="menu-item">
                <S.ItemText>{c.label}</S.ItemText>
                {c.hint && <span className="dim small">{c.hint}</span>}
                <S.ItemIndicator style={{ marginLeft: "auto" }}><Check /></S.ItemIndicator>
              </S.Item>
            ))}
          </S.Viewport>
        </S.Content>
      </S.Portal>
    </S.Root>
  );
}

export function Segments<V extends string>({ value, choices, change, label }: {
  value: V; choices: { value: V; label: string; blocked?: string | false }[]; change: (v: V) => void; label: string;
}) {
  return (
    <RadioGroup.Root className="segments" value={value} onValueChange={(v) => change(v as V)} aria-label={label} orientation="horizontal">
      {choices.map((c) => {
        const item = <RadioGroup.Item key={c.value} value={c.value} disabled={!!c.blocked}>{c.label}</RadioGroup.Item>;
        return c.blocked ? <Tip key={c.value} text={c.blocked}><span>{item}</span></Tip> : item;
      })}
    </RadioGroup.Root>
  );
}

/** A slider with a number you can type. Double-click the name or press Backspace on the handle to reset. */
export function Slider({ label, about, value, neutral, min, max, step, digits = 2, unit, change, commit, disabled }: {
  label: string; about?: string; value: number; neutral: number; min: number; max: number; step: number; digits?: number; unit?: string;
  change: (v: number) => void; commit?: () => void; disabled?: boolean;
}) {
  const id = useId();
  const [draft, setDraft] = useState<string | null>(null);
  const at = (v: number) => ((v - min) / (max - min)) * 100;
  const changed = Math.abs(value - neutral) > step / 2;
  const reset = () => { change(neutral); commit?.(); };
  const type = () => {
    if (draft === null) return;
    const n = Number.parseFloat(draft.replace(",", "."));
    setDraft(null);
    if (Number.isFinite(n)) { change(Math.min(max, Math.max(min, n))); commit?.(); }
  };
  const [a, b] = [at(neutral), at(value)].sort((x, y) => x - y);
  return (
    <div className={cx("slider-row", changed && "changed")}>
      <Tip text={about}><label htmlFor={id} onDoubleClick={reset}>{label}</label></Tip>
      <Sl.Root className="slider" value={[value]} min={min} max={max} step={step} disabled={disabled}
        onValueChange={([v]) => change(v)} onValueCommit={() => commit?.()}
        onKeyDown={(e) => (e.key === "Backspace" || e.key === "Delete") && reset()}>
        <Sl.Track className="track">
          <span className="fill" style={{ left: `${a}%`, width: `${b - a}%` }} />
          <span className="neutral" style={{ left: `${at(neutral)}%` }} />
        </Sl.Track>
        <Sl.Thumb className="thumb" aria-label={label} />
      </Sl.Root>
      <input id={id} className="input num" inputMode="decimal" disabled={disabled} aria-label={`${label}${unit ? `, ${unit}` : ""}`}
        value={draft ?? value.toFixed(digits)} onFocus={(e) => { setDraft(value.toFixed(digits)); e.target.select(); }}
        onChange={(e) => setDraft(e.target.value)} onBlur={type} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
    </div>
  );
}

export function SearchBox({ value, change, label }: { value: string; change: (v: string) => void; label: string }) {
  return (
    <div className="search"><Search aria-hidden />
      <input className="input" type="search" placeholder={label} aria-label={label} value={value} spellCheck={false} onChange={(e) => change(e.target.value)} />
    </div>
  );
}

export interface MenuEntry { label: string; icon?: LucideIcon; run: () => void; danger?: boolean; blocked?: boolean }
type MenuItems = (MenuEntry | "-" | false | null | undefined)[];
export function Menu({ items, children }: { items: MenuItems; children: ReactNode }) {
  return (
    <DM.Root>
      <DM.Trigger asChild>{children}</DM.Trigger>
      <DM.Portal>
        <DM.Content className="menu" sideOffset={4} align="end" collisionPadding={8}>
          {items.map((m, i) => !m ? null : m === "-" ? <DM.Separator key={i} className="menu-sep" /> : (
            <DM.Item key={i} className={cx("menu-item", m.danger && "danger")} disabled={m.blocked} onSelect={m.run}>{m.icon && <m.icon aria-hidden />}{m.label}</DM.Item>
          ))}
        </DM.Content>
      </DM.Portal>
    </DM.Root>
  );
}
export function RightClick({ items, children }: { items: MenuItems; children: ReactNode }) {
  return (
    <CM.Root>
      <CM.Trigger asChild>{children}</CM.Trigger>
      <CM.Portal>
        <CM.Content className="menu" collisionPadding={8}>
          {items.map((m, i) => !m ? null : m === "-" ? <CM.Separator key={i} className="menu-sep" /> : (
            <CM.Item key={i} className={cx("menu-item", m.danger && "danger")} disabled={m.blocked} onSelect={m.run}>{m.icon && <m.icon aria-hidden />}{m.label}</CM.Item>
          ))}
        </CM.Content>
      </CM.Portal>
    </CM.Root>
  );
}

export type Tone = "good" | "warn" | "bad" | "info";
const toneIcon: Record<Tone, LucideIcon> = { good: CircleCheck, warn: TriangleAlert, bad: CircleAlert, info: Info };
export function Tag({ tone, icon, tip, children }: { tone?: Tone; icon?: LucideIcon; tip?: ReactNode; children: ReactNode }) {
  const Icon = icon ?? (tone && toneIcon[tone]);
  const tag = <span className={cx("tag", tone)} tabIndex={tip ? 0 : undefined}>{Icon && <Icon aria-hidden />}{children}</span>;
  return tip ? <Tip text={tip}>{tag}</Tip> : tag;
}
export function Note({ tone = "info", children }: { tone?: Tone; children: ReactNode }) {
  const Icon = toneIcon[tone];
  return <div className={cx("note", tone)} role={tone === "bad" ? "alert" : undefined}><Icon aria-hidden /><div className="grow">{children}</div></div>;
}

const originText: Record<Origin, [string, string]> = {
  measured: ["Measured here", "Read from this PC."],
  "local-file": ["From a file", "Read from a file on this PC."],
  community: ["Community", "Reported by PortWatch users on their own PCs."],
  developer: ["From the developer", "Stated by the project's own files or documentation."],
  derived: ["Worked out", "Worked out by VI Tweaks from other values."],
};
export const Source = ({ origin }: { origin: Origin }) => <Tag tip={originText[origin][1]}>{originText[origin][0]}</Tag>;

/** A reading with its unit, or a dash whose tooltip says why there is none. */
export function Reading({ value, unit, digits = 0 }: { value?: Sourced<number>; unit?: string; digits?: number }) {
  if (!value) return <span className="dim">–</span>;
  if (value.state === "unavailable") return <Tip text={value.reason}><span className="dim" tabIndex={0}>not available</span></Tip>;
  return <span className="num">{value.value.toFixed(digits)}{unit}</span>;
}

export function Head({ title, children, actions }: { title: string; children?: ReactNode; actions?: ReactNode }) {
  return <header className="page-head"><div className="grow"><h1>{title}</h1>{children && <p>{children}</p>}</div>{actions && <div className="actions">{actions}</div>}</header>;
}
export function Empty({ title, children, actions }: { title: string; children?: ReactNode; actions?: ReactNode }) {
  return <div className="empty"><h2>{title}</h2>{children && <p>{children}</p>}{actions && <div className="row">{actions}</div>}</div>;
}
/** Waits a moment before appearing, so quick loads do not flicker. */
export function Loading({ children = "Loading" }: { children?: ReactNode }) {
  const [show, setShow] = useState(false);
  useEffect(() => { const t = setTimeout(() => setShow(true), 150); return () => clearTimeout(t); }, []);
  return show ? <div className="loading" role="status"><span className="spin" />{children}</div> : null;
}
export function Progress({ done, total }: { done: number; total: number | null }) {
  const share = total ? Math.min(1, done / total) : null;
  return <div className={cx("progress", share === null && "unknown")} role="progressbar" aria-valuenow={share === null ? undefined : Math.round(share * 100)} aria-valuemin={0} aria-valuemax={100}><i style={share === null ? undefined : { width: `${share * 100}%` }} /></div>;
}
export const Setting = ({ title, about, children }: { title: ReactNode; about?: ReactNode; children: ReactNode }) => (
  <div className="setting"><div className="what"><h3>{title}</h3>{about && <p>{about}</p>}</div>{children}</div>
);
