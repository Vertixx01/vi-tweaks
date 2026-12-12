# Design

A game launcher's calm: dark tinted glass, one bright accent, rounded cards. Styling is Tailwind v4; the tokens
live at the top of `src/styles.css` and are exposed to Tailwind as colours (`bg-raised`, `text-fg-3`, `bg-accent`, ...).

- **Surfaces:** tinted glass. A near-black base (`#0a0a0e`) carries soft glows (violet and pink bottom left, accent top
  right); title bar, sidebar, side panels and cards are translucent white or black tints with a background blur, so the
  glow shows faintly through. Menus, dialogs and toasts are denser glass and the only things that cast a shadow.
- **Accent:** launcher blue `#26bbff`, for what is selected and for the one main action (dark text on it). Switches and
  checkboxes use the deeper `#0f7bd8`. The user can change the accent.
- **Alignment:** page titles, cards and list text share one 24px left edge; table text inside a card lines up with
  the card heading.
- **Sidebar:** a header with the mark, name and version and the collapse button, then pages grouped under small sentence-case labels with a hairline; the current page gets a raised tile and a short
  accent bar at its leading edge. The last group sits at the bottom.
- **Status:** green, amber and red always come with an icon and words.
- **Charts:** `#26bbff`, `#f0a020`, `#4ade80`, `#e05a8f`, in that order. One axis per chart.
- **Type:** Segoe UI Variable. Numbers use tabular figures. Monospace is for file paths, code and logs.
- **Layout:** each page is shaped by its job. Picture is a workspace, Community and Mods are a list with details,
  Performance is stacked charts. Sections in the main area are stacked cards (16px radius); in side panels they are separated by hairlines. No card grids. Smallest window is 1000x640.
- **Motion:** short, and only in answer to an action. Windows' reduced-motion setting is followed.
- **Words:** plain, sentence case, no internal names. Errors say what happened and what to do.
- **States:** every page has loading, empty and error states. Blocked buttons say why. Missing values show a dash and
  a reason, never zero.
