import { createContext, useCallback, useContext, useRef, useState, type ReactNode } from "react";
import type { IconDefinition } from "@fortawesome/fontawesome-svg-core";
import { faCheck } from "@fortawesome/free-solid-svg-icons";
import { FontAwesomeIcon } from "@fortawesome/react-fontawesome";

type Toast = { id: number; text: string; icon: IconDefinition; out: boolean };
const Ctx = createContext<(text: string, icon?: IconDefinition) => void>(() => {});

export const useToast = () => useContext(Ctx);

/** Single status toast like the demo: replaces the previous one, fades after 2.6 s. */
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
  return (
    <Ctx.Provider value={show}>
      {children}
      {toast && (
        <div key={toast.id} className={`toast${toast.out ? " out" : ""}`} role="status">
          <i aria-hidden="true">
            <FontAwesomeIcon icon={toast.icon} />
          </i>
          {toast.text}
        </div>
      )}
    </Ctx.Provider>
  );
}
