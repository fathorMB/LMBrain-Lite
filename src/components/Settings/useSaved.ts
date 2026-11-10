import { useEffect, useRef, useState } from "react";

/** How long the check mark stays after a setting changes. */
export const SAVED_MS = 1600;

/** A check mark that shows for a moment after `flash()`. */
export function useSaved(): [saved: boolean, flash: () => void] {
  const [stamp, setStamp] = useState(0);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const flash = () => {
    window.clearTimeout(timer.current);
    setStamp(Date.now());
    timer.current = window.setTimeout(() => setStamp(0), SAVED_MS);
  };
  return [stamp !== 0, flash];
}
