import type { SVGProps } from "react";

type P = SVGProps<SVGSVGElement>;

function base(props: P) {
  return {
    width: 18,
    height: 18,
    viewBox: "0 0 24 24",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.8,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    "aria-hidden": true,
    ...props,
  };
}

export const I = {
  grid: (p: P = {}) => (<svg {...base(p)}><rect x="3" y="3" width="7" height="7" rx="1.5" /><rect x="14" y="3" width="7" height="7" rx="1.5" /><rect x="3" y="14" width="7" height="7" rx="1.5" /><rect x="14" y="14" width="7" height="7" rx="1.5" /></svg>),
  layers: (p: P = {}) => (<svg {...base(p)}><path d="m12 3 9 5-9 5-9-5 9-5Z" /><path d="m3 13 9 5 9-5" /></svg>),
  globe: (p: P = {}) => (<svg {...base(p)}><circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3c2.5 2.6 3.8 5.7 3.8 9S14.5 18.4 12 21c-2.5-2.6-3.8-5.7-3.8-9S9.5 5.6 12 3Z" /></svg>),
  droplet: (p: P = {}) => (<svg {...base(p)}><path d="M12 3s6 6.2 6 10.2A6 6 0 0 1 6 13.2C6 9.2 12 3 12 3Z" /></svg>),
  gauge: (p: P = {}) => (<svg {...base(p)}><path d="M4 14a8 8 0 1 1 16 0" /><path d="m12 14 4-4" /><circle cx="12" cy="14" r="1" /><path d="M2 18h20" /></svg>),
  cpu: (p: P = {}) => (<svg {...base(p)}><rect x="6" y="6" width="12" height="12" rx="2" /><rect x="10" y="10" width="4" height="4" />{/* pins */}<path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4" /></svg>),
  spark: (p: P = {}) => (<svg {...base(p)}><path d="M12 2l1.8 6.2L20 10l-6.2 1.8L12 18l-1.8-6.2L4 10l6.2-1.8L12 2Z" /><path d="M19 15l.8 2.7L22.5 18.5l-2.7.8L19 22l-.8-2.7-2.7-.8 2.7-.8L19 15Z" /></svg>),
  activity: (p: P = {}) => (<svg {...base(p)}><path d="M3 12h4l2.5-6 4 12L16 12h5" /></svg>),
  puzzle: (p: P = {}) => (<svg {...base(p)}><path d="M9 3h6v3a2 2 0 1 0 2 2h4v6h-3a2 2 0 1 0-2 2v5H9v-3a2 2 0 1 0-2-2H3V9h3a2 2 0 1 0 2-2V3Z" transform="translate(0,-1)" /></svg>),
  gear: (p: P = {}) => (<svg {...base(p)}><circle cx="12" cy="12" r="3.2" /><path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M19.1 4.9 17 7M7 17l-2.1 2.1" /></svg>),
  search: (p: P = {}) => (<svg {...base(p)}><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>),
  play: (p: P = {}) => (<svg {...base(p)}><path d="M7 4.5v15l12-7.5-12-7.5Z" fill="currentColor" stroke="none" /></svg>),
  stop: (p: P = {}) => (<svg {...base(p)}><rect x="6" y="6" width="12" height="12" rx="1.5" fill="currentColor" stroke="none" /></svg>),
  scan: (p: P = {}) => (<svg {...base(p)}><path d="M4 8V5a1 1 0 0 1 1-1h3M16 4h3a1 1 0 0 1 1 1v3M20 16v3a1 1 0 0 1-1 1h-3M8 20H5a1 1 0 0 1-1-1v-3" /><path d="M8 12h8" /></svg>),
  shield: (p: P = {}) => (<svg {...base(p)}><path d="M12 3l7 3v5c0 5-3.2 8.2-7 10-3.8-1.8-7-5-7-10V6l7-3Z" /><path d="m9 12 2 2 4-4" /></svg>),
  external: (p: P = {}) => (<svg {...base(p)}><path d="M14 4h6v6M20 4 11 13M9 5H6a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-3" /></svg>),
  sun: (p: P = {}) => (<svg {...base(p)}><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M19.1 4.9l-1.4 1.4M6.3 17.7l-1.4 1.4" /></svg>),
  check: (p: P = {}) => (<svg {...base(p)}><path d="m4 12.5 5 5L20 6.5" /></svg>),
  alert: (p: P = {}) => (<svg {...base(p)}><path d="M12 3 2.5 20h19L12 3Z" /><path d="M12 10v4M12 17.2v.3" /></svg>),
  refresh: (p: P = {}) => (<svg {...base(p)}><path d="M20 12a8 8 0 1 1-2.3-5.6M20 3v5h-5" /></svg>),
  x: (p: P = {}) => (<svg {...base(p)}><path d="m5 5 14 14M19 5 5 19" /></svg>),
  minus: (p: P = {}) => (<svg {...base(p)}><path d="M5 12h14" /></svg>),
  max: (p: P = {}) => (<svg {...base(p)}><rect x="5" y="5" width="14" height="14" rx="1.5" /></svg>),
  palette: (p: P = {}) => (<svg {...base(p)}><circle cx="12" cy="12" r="9" /><circle cx="9" cy="10" r="1.1" fill="currentColor" /><circle cx="13" cy="8.5" r="1.1" fill="currentColor" /><circle cx="15.5" cy="12" r="1.1" fill="currentColor" /><path d="M12 16a2 2 0 0 1 0-4" /></svg>),
  sliders: (p: P = {}) => (<svg {...base(p)}><path d="M4 7h16M4 17h16M9 4v6M15 14v6" /></svg>),
  download: (p: P = {}) => (<svg {...base(p)}><path d="M12 3v12m0 0-4-4m4 4 4-4M4 19h16" /></svg>),
  upload: (p: P = {}) => (<svg {...base(p)}><path d="M12 15V3m0 0L8 7m4-4 4 4M4 19h16" /></svg>),
  terminal: (p: P = {}) => (<svg {...base(p)}><rect x="3" y="4" width="18" height="16" rx="2" /><path d="m7 9 3 3-3 3M13 15h4" /></svg>),
  copy: (p: P = {}) => (<svg {...base(p)}><rect x="9" y="9" width="11" height="11" rx="2" /><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" /></svg>),
} as const;

export type IconName = keyof typeof I;
