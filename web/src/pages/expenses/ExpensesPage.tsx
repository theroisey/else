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
import { NewExpenseDialog } from "./NewExpenseDialog";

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
      toast("Gider ödendi olarak işaretlendi");
    } catch (err) {
      fail(err);
    }
  };
  return (
    <>
      <Head title="Giderler" sub="Şirket giderleri. Yalnızca yöneticiler görür.">
        <Button variant="pri" onClick={() => setAdding(true)}>
          <Icon icon={faPlus} />
          Yeni gider
        </Button>
      </Head>
      <div className="kpis">
        <Kpi label={`${monthName(Number(month.slice(5, 7)) - 1)} giderleri`} sub={`${monthCount} kayıt`}>
          <CurrencyLines totals={data?.month_total ?? []} />
        </Kpi>
        <Kpi label="Ödenmemiş" sub={`${unpaid} gider`} tone="da">
          <CurrencyLines totals={data?.unpaid_total ?? []} />
        </Kpi>
      </div>
      <Card>
        {rows.length ? (
          <div className="tw">
            <table className="stack">
              <thead>
                <tr>
                  <th>Tarih</th>
                  <th>Gider</th>
                  <th>Müşteri</th>
                  <th className="num">Tutar</th>
                  <th>Durum</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((e) => (
                  <tr key={e.id}>
                    <td data-l="Tarih" className="nw muted">
                      {fd(e.expense_date)}
                    </td>
                    <td data-l="Gider">
                      <b>{e.title}</b>
                      <div className="sub">{e.category}</div>
                    </td>
                    <td data-l="Müşteri">{e.client_name ? short(e.client_name) : <span className="muted">Şirket içi</span>}</td>
                    <td className="num" data-l="Tutar">
                      <b>{formatMinor(e.amount, e.currency)}</b>
                    </td>
                    <td data-l="Durum">
                      {e.paid ? (
                        <Badge tone="ok">Ödendi</Badge>
                      ) : (
                        <Button size="sm" disabled={pay.pending} onClick={() => markPaid(e)}>
                          <Icon icon={faCheck} />
                          Ödendi
                        </Button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <Empty icon={faWallet}>Gider yok.</Empty>
        )}
      </Card>
      <NewExpenseDialog open={adding} onClose={() => setAdding(false)} />
    </>
  );
}
