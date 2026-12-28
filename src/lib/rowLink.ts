import type { KeyboardEvent } from "react";

/** Makes a clickable table row reachable and usable from the keyboard. */
export function rowLink(open: () => void) {
  return {
    tabIndex: 0,
    onClick: open,
    onKeyDown: (e: KeyboardEvent) => {
      if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); open(); }
    },
  };
}
