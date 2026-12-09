import { useNavigate } from "react-router";
import { faListCheck } from "@fortawesome/free-solid-svg-icons";
import type { Task } from "../../api/work";
import { useWrite } from "../../api/money";
import { Empty } from "../../ui/Empty";
import type { Me } from "../../api/client";
import { daysBetween, fd, roleOf, short, todayIso, useErrorToast } from "../common";
import { t } from "../../i18n";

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
  if (!list.length) return <Empty icon={faListCheck}>{t("task.none")}</Empty>;
  const toggle = (task: Task) => w.run(`/api/tasks/${task.id}/done`, { done: !task.done }).catch(fail);
  return (
    <ul className="rows">
      {list.map((task) => {
        const late = !task.done && task.due_date != null && task.due_date < today;
        return (
          <li key={task.id} className={task.done ? "done" : ""}>
            <div className="lm">
              <input
                type="checkbox"
                className="chk"
                checked={task.done}
                disabled={readOnly || (!admin && task.assignee_id !== self)}
                onChange={() => toggle(task)}
                aria-label={t("req.status.done")}
              />
              <div style={{ minWidth: 0 }}>
                <div className="t">{task.title}</div>
                <div className="d">
                  {task.client_name ? `${short(task.client_name)} · ` : ""}
                  {task.assignee_name}
                  {task.request_id && (
                    <>
                      {" · "}
                      <button type="button" className="lnk" style={{ fontSize: 12 }} onClick={() => nav(`/requests/${task.request_id}`)}>
                        #{task.request_number}
                      </button>
                    </>
                  )}
                </div>
              </div>
            </div>
            {task.due_date && (
              <span className={`small nw ${late ? "neg" : "muted"}`} style={{ fontWeight: 600 }}>
                {task.due_date === today
                  ? t("task.today")
                  : late
                    ? t("task.daysLate", { n: daysBetween(task.due_date, today) })
                    : fd(task.due_date)}
              </span>
            )}
          </li>
        );
      })}
    </ul>
  );
}
