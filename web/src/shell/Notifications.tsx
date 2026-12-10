import { useEffect, useRef } from "react";
import { useNavigate } from "react-router";
import { faBell } from "@fortawesome/free-solid-svg-icons";
import { useNotifications, type Notification } from "../api/requests";
import { intlLocale, t } from "../i18n";
import { Icon } from "../ui/Icon";

/** "dün", "3 gün önce": the largest whole unit, like the demo's notification times. */
export function ago(iso: string, now = Date.now()): string {
  const s = Math.round((new Date(iso).getTime() - now) / 1000);
  const f = new Intl.RelativeTimeFormat(intlLocale(), { numeric: "auto" });
  const units: [Intl.RelativeTimeFormatUnit, number][] = [
    ["week", 604800],
    ["day", 86400],
    ["hour", 3600],
    ["minute", 60],
  ];
  for (const [u, n] of units) if (Math.abs(s) >= n) return f.format(Math.round(s / n), u);
  return f.format(0, "minute");
}

/** Demo bell: a dot for unread notifications and the `.pop` list of the latest ones. */
export function Bell({ open, onToggle, onClose }: { open: boolean; onToggle: () => void; onClose: () => void }) {
  const { data } = useNotifications();
  const navigate = useNavigate();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    const onDown = (e: MouseEvent) => {
      if (!box.current?.contains(e.target as Node)) onClose();
    };
    window.addEventListener("keydown", onKey);
    document.addEventListener("mousedown", onDown);
    return () => {
      window.removeEventListener("keydown", onKey);
      document.removeEventListener("mousedown", onDown);
    };
  }, [open, onClose]);
  const items = data?.items ?? [];
  const pick = (n: Notification) => {
    onClose();
    navigate(`/requests/${n.request_id}`);
  };
  return (
    <div ref={box} className="bell">
      <button type="button" className="ibtn" aria-label={t("shell.notifications")} aria-expanded={open} onClick={onToggle}>
        <Icon icon={faBell} />
        {(data?.unread ?? 0) > 0 && <span className="dot" data-testid="bell-dot" />}
      </button>
      {open && (
        <div className="pop">
          <h2>{t("shell.notifications")}</h2>
          {items.length === 0 ? (
            <div className="empty">{t("notif.empty")}</div>
          ) : (
            <ul className="rows">
              {items.map((n) => (
                <li key={n.id} className={`click${n.read ? " read" : ""}`} onClick={() => pick(n)}>
                  <div className="lm">
                    <span className="ico">
                      <Icon icon={faBell} />
                    </span>
                    <div>
                      <button type="button" className="t">
                        {t(`notif.${n.kind}`)}
                      </button>
                      <div className="d">
                        #{n.request_number} · {n.request_title}
                      </div>
                    </div>
                  </div>
                  <span className="small muted nw">{ago(n.created_at)}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}
