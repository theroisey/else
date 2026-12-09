import { useNavigate } from "react-router";
import { faListCheck } from "@fortawesome/free-solid-svg-icons";
import type { Task } from "../../api/work";
import { useWrite } from "../../api/money";
import { Empty } from "../../ui/Empty";
import type { Me } from "../../api/client";
import { daysBetween, fd, roleOf, short, todayIso, useErrorToast } from "../common";

/** Demo `taskRows`: a checkbox, the client and assignee line, and the due text. */
/** `me` limits the checkbox to the caller's own tasks unless they are an admin. */
export function TaskRows({ list, me }: { list: Task[]; me: Me }) {
  const readOnly = me.view_as != null;
  const admin = roleOf(me) === "admin";
  const self = me.view_as?.id ?? me.id;
  const nav = useNavigate();
  const w = useWrite<{ done: boolean }, Task>("POST");
  const fail = useErrorToast();
  const today = todayIso();
  if (!list.length) return <Empty icon={faListCheck}>Görev bulunmuyor.</Empty>;
  const toggle = (t: Task) => w.run(`/api/tasks/${t.id}/done`, { done: !t.done }).catch(fail);
  return (
    <ul className="rows">
      {list.map((t) => {
        const late = !t.done && t.due_date != null && t.due_date < today;
        return (
          <li key={t.id} className={t.done ? "done" : ""}>
            <div className="lm">
              <input
                type="checkbox"
                className="chk"
                checked={t.done}
                disabled={readOnly || (!admin && t.assignee_id !== self)}
                onChange={() => toggle(t)}
                aria-label="Tamamlandı"
              />
              <div style={{ minWidth: 0 }}>
                <div className="t">{t.title}</div>
                <div className="d">
                  {t.client_name ? `${short(t.client_name)} · ` : ""}
                  {t.assignee_name}
                  {t.request_id && (
                    <>
                      {" · "}
                      <button type="button" className="lnk" style={{ fontSize: 12 }} onClick={() => nav(`/requests/${t.request_id}`)}>
                        #{t.request_number}
                      </button>
                    </>
                  )}
                </div>
              </div>
            </div>
            {t.due_date && (
              <span className={`small nw ${late ? "neg" : "muted"}`} style={{ fontWeight: 600 }}>
                {t.due_date === today ? "Bugün" : late ? `${daysBetween(t.due_date, today)} gün gecikti` : fd(t.due_date)}
              </span>
            )}
          </li>
        );
      })}
    </ul>
  );
}
