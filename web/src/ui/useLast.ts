import { useRef } from "react";

/**
 * The latest non-null value. A dialog whose subject is cleared on close keeps
 * rendering the last subject, so its exit animation has something to show.
 */
export function useLast<T>(value: T | null | undefined): T | undefined {
  const last = useRef<T | undefined>(undefined);
  if (value != null) last.current = value;
  return last.current;
}
