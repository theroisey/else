import { faBell } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import type { Reminder } from "../../api/work";
import { useWrite } from "../../api/money";
import { Empty } from "../../ui/Empty";
import { Icon } from "../../ui/Icon";
import { roleOf, short, useErrorToast, when } from "../common";
import { t } from "../../i18n";

/**
 * Demo `remRows`. Deviation: a t("req.status.done") checkbox for the owner or an admin, so a reminder
 * can leave the list once handled.
 */
export function ReminderRows({ list, me }: { list: Reminder[]; me: Me }) {
  const w = useWrite<object, Reminder>("POST");
  const fail = useErrorToast();
  const admin = roleOf(me) === "admin";
  const readOnly = me.view_as != null;
  if (!list.length) return <Empty icon={faBell}>{t("task.noReminders")}</Empty>;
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
                aria-label={t("req.status.done")}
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
