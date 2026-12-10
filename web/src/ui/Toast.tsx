import { createContext, useCallback, useContext, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import type { IconDefinition } from "@fortawesome/fontawesome-svg-core";
import { faCheck } from "@fortawesome/free-solid-svg-icons";
import { FontAwesomeIcon } from "@fortawesome/react-fontawesome";

type Toast = { id: number; text: string; icon: IconDefinition; out: boolean };
const Ctx = createContext<(text: string, icon?: IconDefinition) => void>(() => {});

export const useToast = () => useContext(Ctx);

/** Browsers (and test DOMs) without the Popover API get a plain fixed toast. */
const POPOVER = typeof HTMLElement !== "undefined" && typeof HTMLElement.prototype.showPopover === "function";

/**
 * Single status toast like the demo: replaces the previous one, fades after 2.6 s.
 * It is a manual popover so it joins the top layer above any open modal dialog;
 * as a plain fixed element it would sit under the dialog's backdrop.
 */
export function ToastProvider({ children }: { children: ReactNode }) {
  const [toast, setToast] = useState<Toast | null>(null);
  const timers = useRef<ReturnType<typeof setTimeout>[]>([]);
  const show = useCallback((text: string, icon: IconDefinition = faCheck) => {
    timers.current.forEach(clearTimeout);
    const id = Date.now();
    setToast({ id, text, icon, out: false });
    timers.current = [
      setTimeout(() => setToast((x) => (x && x.id === id ? { ...x, out: true } : x)), 2600),
      setTimeout(() => setToast((x) => (x && x.id === id ? null : x)), 2900),
    ];
  }, []);
  const el = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const node = el.current;
    if (POPOVER && node && !node.matches(":popover-open")) node.showPopover();
  }, [toast?.id]);
  return (
    <Ctx.Provider value={show}>
      {children}
      {toast && (
        <div key={toast.id} ref={el} popover={POPOVER ? "manual" : undefined} className={`toast${toast.out ? " out" : ""}`} role="status">
          <i aria-hidden="true">
            <FontAwesomeIcon icon={toast.icon} />
          </i>
          {toast.text}
        </div>
      )}
    </Ctx.Provider>
  );
}
