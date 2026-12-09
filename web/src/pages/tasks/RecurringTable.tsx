import { faRepeat } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import type { Recurring } from "../../api/work";
import { useWrite } from "../../api/money";
import { Button } from "../../ui/Button";
import { Empty } from "../../ui/Empty";
import { Av, fd, roleOf, short, useErrorToast } from "../common";
import { ruleLabel } from "./rule";

/** Demo recurring table. Deviation: a pause/resume button for an admin or the assignee. */
export function RecurringTable({ list, me }: { list: Recurring[]; me: Me }) {
  const w = useWrite<{ active: boolean }, Recurring>("POST");
  const fail = useErrorToast();
  const admin = roleOf(me) === "admin";
  const readOnly = me.view_as != null;
  if (!list.length) return <Empty icon={faRepeat}>Tekrarlayan görev yok.</Empty>;
  return (
    <div className="tw">
      <table className="stack">
        <thead>
          <tr>
            <th>Görev</th>
            <th>Tekrar</th>
            <th>Kime</th>
            <th>Müşteri</th>
            <th className="num">Sonraki</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {list.map((g) => (
            <tr key={g.id} className={g.active ? "" : "muted"}>
              <td data-l="Görev">
                <b>{g.title}</b>
              </td>
              <td data-l="Tekrar">{ruleLabel(g)}</td>
              <td data-l="Kime">
                <span className="cellu">
                  <Av name={g.assignee_name} sm />
                  {g.assignee_name}
                </span>
              </td>
              <td data-l="Müşteri">{g.client_name ? short(g.client_name) : <span className="muted">—</span>}</td>
              <td data-l="Sonraki" className="num">
                {g.active ? fd(g.next_date) : "Durduruldu"}
              </td>
              <td className="num">
                {(admin || g.assignee_id === me.id) && !readOnly && (
                  <Button size="sm" onClick={() => w.run(`/api/recurring/${g.id}/active`, { active: !g.active }).catch(fail)}>
                    {g.active ? "Durdur" : "Sürdür"}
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
