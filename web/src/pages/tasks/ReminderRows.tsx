import { faBell } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import type { Reminder } from "../../api/work";
import { useWrite } from "../../api/money";
import { Empty } from "../../ui/Empty";
import { Icon } from "../../ui/Icon";
import { fd, roleOf, short, useErrorToast } from "../common";

/** `15 Ara 2026 10:00` for a UTC instant, in the office's timezone (the one it was entered in). */
const when = (at: string, timeZone?: string) => {
  const parts = Object.fromEntries(
    new Intl.DateTimeFormat("en-CA", {
      timeZone,
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
      hourCycle: "h23",
    })
      .formatToParts(new Date(at))
      .map((p) => [p.type, p.value]),
  );
  return `${fd(`${parts.year}-${parts.month}-${parts.day}`)} ${parts.hour}:${parts.minute}`;
};

/**
 * Demo `remRows`. Deviation: a "Tamamlandı" checkbox for the owner or an admin, so a reminder
 * can leave the list once handled.
 */
export function ReminderRows({ list, me }: { list: Reminder[]; me: Me }) {
  const w = useWrite<object, Reminder>("POST");
  const fail = useErrorToast();
  const admin = roleOf(me) === "admin";
  const readOnly = me.view_as != null;
  if (!list.length) return <Empty icon={faBell}>Hatırlatıcı yok.</Empty>;
  return (
    <ul className="rows">
      {list.map((h) => (
        <li key={h.id} className={h.done ? "done" : ""}>
          <div className="lm">
            {(admin || h.owner_id === me.id) && !readOnly ? (
              <input
                type="checkbox"
                className="chk"
                checked={h.done}
                disabled={h.done}
                onChange={() => w.run(`/api/reminders/${h.id}/done`, {}).catch(fail)}
                aria-label="Tamamlandı"
              />
            ) : (
              <span className="ico">
                <Icon icon={faBell} />
              </span>
            )}
            <div>
              <div className="t">{h.text}</div>
              <div className="d">
                {h.client_name ? `${short(h.client_name)} · ` : ""}
                {h.owner_name}
              </div>
            </div>
          </div>
          <span className={`small nw ${h.fired && !h.done ? "neg" : "muted"}`} style={{ fontWeight: 600 }}>
            {when(h.at, me.timezone)}
          </span>
        </li>
      ))}
    </ul>
  );
}
