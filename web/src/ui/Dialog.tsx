import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { faXmark } from "@fortawesome/free-solid-svg-icons";
import { Icon } from "./Icon";
import { t } from "../i18n";

type Props = {
  open: boolean;
  title: string;
  sub?: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
};

const reduced = () => window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
/** Fallback when no `animationend` arrives (a busy tab, or no CSS): `dOut` runs 200 ms. */
const EXIT_MS = 260;

/** Modal `<dialog>` with the demo's double frame and open/close animation. */
export function Dialog({ open, title, sub, onClose, children, footer }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const [closing, setClosing] = useState(false);
  const titleId = useId();

  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open) {
      // Also when it reopens during its exit: the close timer is gone, so drop `closing`.
      setClosing(false);
      if (!d.open) d.showModal?.();
    } else if (d.open) {
      if (reduced()) {
        d.close();
        return;
      }
      setClosing(true);
      // Close when the exit animation really ends, so a slow frame never cuts it short.
      const finish = () => {
        clearTimeout(tm);
        d.removeEventListener("animationend", onEnd);
        setClosing(false);
        d.close();
      };
      const onEnd = (e: AnimationEvent) => {
        if (e.target === d && e.animationName === "dOut") finish();
      };
      const tm = setTimeout(finish, EXIT_MS);
      d.addEventListener("animationend", onEnd);
      return () => {
        clearTimeout(tm);
        d.removeEventListener("animationend", onEnd);
      };
    }
  }, [open]);

  return (
    <dialog
      ref={ref}
      className={closing ? "closing" : undefined}
      aria-labelledby={titleId}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onClick={(e) => {
        if (e.target === ref.current) onClose();
      }}
    >
      <form method="dialog" onSubmit={(e) => e.preventDefault()}>
        <div className="dh">
          <div>
            <h2 id={titleId}>{title}</h2>
            {sub && <p>{sub}</p>}
          </div>
          <button type="button" className="ibtn" aria-label={t("dialog.close")} onClick={onClose}>
            <Icon icon={faXmark} />
          </button>
        </div>
        <div className="db">{children}</div>
        {footer && <div className="df">{footer}</div>}
      </form>
    </dialog>
  );
}
