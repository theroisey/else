import { faRepeat } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import type { Recurring } from "../../api/work";
import { useWrite } from "../../api/money";
import { Button } from "../../ui/Button";
import { Empty } from "../../ui/Empty";
import { Av, fd, roleOf, short, useErrorToast } from "../common";
import { ruleLabel } from "./rule";
import { t } from "../../i18n";

/** Demo recurring table. Deviation: a pause/resume button for an admin or the assignee. */
export function RecurringTable({ list, me }: { list: Recurring[]; me: Me }) {
  const w = useWrite<{ active: boolean }, Recurring>("POST");
  const fail = useErrorToast();
  const admin = roleOf(me) === "admin";
  const readOnly = me.view_as != null;
  if (!list.length) return <Empty icon={faRepeat}>{t("task.noRecurring")}</Empty>;
  return (
    <div className="tw">
      <table className="stack">
        <thead>
          <tr>
            <th>{t("task.task")}</th>
            <th>{t("task.repeat")}</th>
            <th>{t("req.to")}</th>
            <th>{t("role.client")}</th>
            <th className="num">{t("task.next")}</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {list.map((g) => (
            <tr key={g.id} className={g.active ? "" : "muted"}>
              <td data-l={t("task.task")}>
                <b>{g.title}</b>
              </td>
              <td data-l={t("task.repeat")}>{ruleLabel(g)}</td>
              <td data-l={t("req.to")}>
                <span className="cellu">
                  <Av name={g.assignee_name} sm />
                  {g.assignee_name}
                </span>
              </td>
              <td data-l={t("role.client")}>{g.client_name ? short(g.client_name) : <span className="muted">—</span>}</td>
              <td data-l={t("task.next")} className="num">
                {g.active ? fd(g.next_date) : t("task.paused")}
              </td>
              <td className="num">
                {(admin || g.assignee_id === me.id) && !readOnly && (
                  <Button size="sm" onClick={() => w.run(`/api/recurring/${g.id}/active`, { active: !g.active }).catch(fail)}>
                    {g.active ? t("task.pause") : t("task.resume")}
                  </Button>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
