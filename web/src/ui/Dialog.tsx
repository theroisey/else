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

/** Modal `<dialog>` with the demo's double frame and open/close animation. */
export function Dialog({ open, title, sub, onClose, children, footer }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const [closing, setClosing] = useState(false);
  const titleId = useId();

  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) {
      setClosing(false);
      d.showModal?.();
    } else if (!open && d.open) {
      if (reduced()) {
        d.close();
        return;
      }
      setClosing(true);
      const tm = setTimeout(() => {
        setClosing(false);
        d.close();
      }, 170);
      return () => clearTimeout(tm);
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
