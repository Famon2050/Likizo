import { useEffect } from "react";

export const IDLE_MINUTES = 15;

/** Calls `signOut` after a quarter of an hour without a key press or pointer movement, sleep included. */
export function useIdleSignOut(signOut: () => void) {
  useEffect(() => {
    let last = Date.now();
    const check = () => { if (Date.now() - last >= IDLE_MINUTES * 60_000) signOut(); };
    // checked before the clock is reset, so waking the computer does not count as activity
    const touch = () => { check(); last = Date.now(); };
    const events = ["pointerdown", "pointermove", "keydown", "wheel"] as const;
    events.forEach((e) => window.addEventListener(e, touch, { passive: true }));
    const timer = window.setInterval(check, 15_000);
    return () => { events.forEach((e) => window.removeEventListener(e, touch)); window.clearInterval(timer); };
  }, [signOut]);
}
