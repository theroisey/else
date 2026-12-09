import { useState } from "react";
import { faCheck, faPlus, faWallet } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useExpenses, useWrite, type Expense } from "../../api/money";
import { formatMinor } from "../../money";
import { Badge } from "../../ui/Badge";
import { Button } from "../../ui/Button";
import { CurrencyLines } from "../../ui/CurrencyLines";
import { Empty } from "../../ui/Empty";
import { Icon } from "../../ui/Icon";
import { Kpi } from "../../ui/Kpi";
import { useToast } from "../../ui/Toast";
import { Card, fd, Head, monthName, short, todayIso, useErrorToast } from "../common";
import { categoryLabel, NewExpenseDialog } from "./NewExpenseDialog";
import { t } from "../../i18n";

/** Demo `P.expenses`. Admin only. */
export function ExpensesPage(_: { me: Me }) {
  const { data } = useExpenses();
  const [adding, setAdding] = useState(false);
  const toast = useToast();
  const fail = useErrorToast();
  const pay = useWrite<object, Expense>("POST");
  const rows = data?.rows ?? [];
  const month = todayIso().slice(0, 7);
  const monthCount = rows.filter((e) => e.expense_date.startsWith(month)).length;
  const unpaid = rows.filter((e) => !e.paid).length;
  const markPaid = async (e: Expense) => {
    try {
      pay.fresh();
      await pay.run(`/api/expenses/${e.id}/paid`, {});
      toast(t("expense.paidToast"));
    } catch (err) {
      fail(err);
    }
  };
  return (
    <>
      <Head title={t("nav.expenses")} sub={t("expense.lead")}>
        <Button variant="pri" onClick={() => setAdding(true)}>
          <Icon icon={faPlus} />
          {t("expense.new")}
        </Button>
      </Head>
      <div className="kpis">
        <Kpi
          label={t("expense.monthTotal", { month: monthName(Number(month.slice(5, 7)) - 1) })}
          sub={t("common.records", { n: monthCount })}
        >
          <CurrencyLines totals={data?.month_total ?? []} />
        </Kpi>
        <Kpi label={t("expense.unpaid")} sub={t("expense.count", { n: unpaid })} tone="da">
          <CurrencyLines totals={data?.unpaid_total ?? []} />
        </Kpi>
      </div>
      <Card>
        {rows.length ? (
          <div className="tw">
            <table className="stack">
              <thead>
                <tr>
                  <th>{t("common.date")}</th>
                  <th>{t("expense.expense")}</th>
                  <th>{t("role.client")}</th>
                  <th className="num">{t("money.amount")}</th>
                  <th>{t("common.status")}</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((e) => (
                  <tr key={e.id}>
                    <td data-l={t("common.date")} className="nw muted">
                      {fd(e.expense_date)}
                    </td>
                    <td data-l={t("expense.expense")}>
                      <b>{e.title}</b>
                      <div className="sub">{categoryLabel(e.category)}</div>
                    </td>
                    <td data-l={t("role.client")}>
                      {e.client_name ? short(e.client_name) : <span className="muted">{t("expense.internal")}</span>}
                    </td>
                    <td className="num" data-l={t("money.amount")}>
                      <b>{formatMinor(e.amount, e.currency)}</b>
                    </td>
                    <td data-l={t("common.status")}>
                      {e.paid ? (
                        <Badge tone="ok">{t("charge.paid")}</Badge>
                      ) : (
                        <Button size="sm" disabled={pay.pending} onClick={() => markPaid(e)}>
                          <Icon icon={faCheck} />
                          {t("charge.paid")}
                        </Button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <Empty icon={faWallet}>{t("expense.none")}</Empty>
        )}
      </Card>
      <NewExpenseDialog open={adding} onClose={() => setAdding(false)} />
    </>
  );
}
