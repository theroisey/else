import { useState } from "react";
import { faPlus } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useCharges, useClients, usePaymentHistory, type Charge, type ChargeFilter } from "../../api/money";
import { formatMinor, sumByCurrency, SELECTABLE } from "../../money";
import { Badge } from "../../ui/Badge";
import { Button } from "../../ui/Button";
import { CurrencyLines } from "../../ui/CurrencyLines";
import { Empty } from "../../ui/Empty";
import { SelectField } from "../../ui/Form";
import { Icon } from "../../ui/Icon";
import { Kpi } from "../../ui/Kpi";
import { Card, chargeTitle, fd, Head, roleOf, short, todayIso } from "../common";
import { ChargeDialog } from "./ChargeDialog";
import { ChargesTable } from "./ChargesTable";
import { NewChargeDialog } from "./NewChargeDialog";
import { PayDialog } from "./PayDialog";
import { t } from "../../i18n";

const STATUS = [
  ["open", "charge.f.open"],
  ["overdue", "charge.f.overdue"],
  ["partial", "charge.f.partial"],
  ["pending", "charge.f.pending"],
  ["paid", "charge.f.paid"],
  ["cancelled", "charge.f.cancelled"],
  ["all", "common.all"],
] as const;

/** Demo `P.charges`: filters and table for admins, KPIs and history for clients. */
export function ChargesPage({ me }: { me: Me }) {
  return roleOf(me) === "client" ? <ClientCharges me={me} /> : <AdminCharges me={me} />;
}

function AdminCharges({ me }: { me: Me }) {
  const [f, setF] = useState<ChargeFilter>({ status: "open" });
  const { data } = useCharges(f);
  const { data: clients = [] } = useClients();
  const [open, setOpen] = useState<string | null>(null);
  const [paying, setPaying] = useState<Charge | null | "pick">(null);
  const [adding, setAdding] = useState(false);
  const admin = roleOf(me) === "admin";
  const rows = data?.rows ?? [];
  const remaining = (data?.remaining ?? []).map((x) => formatMinor(x.amount, x.currency)).join("  ·  ") || "—";
  return (
    <>
      <Head title={t("nav.charges")} sub={t("charge.lead")}>
        {admin && (
          <>
            <Button onClick={() => setAdding(true)}>
              <Icon icon={faPlus} />
              {t("charge.manual")}
            </Button>
            <Button variant="pri" onClick={() => setPaying("pick")}>
              <Icon icon={faPlus} />
              {t("today.enterPayment")}
            </Button>
          </>
        )}
      </Head>
      <div className="filters">
        <SelectField
          label={t("common.status")}
          name="st"
          value={f.status ?? "open"}
          onChange={(v) => setF({ ...f, status: v })}
          options={STATUS.map(([value, label]) => ({ value, label: t(label) }))}
        />
        <SelectField
          label={t("money.currency")}
          name="cur"
          value={f.currency ?? ""}
          onChange={(v) => setF({ ...f, currency: v || undefined })}
          options={[{ value: "", label: t("common.all") }, ...SELECTABLE.map((c) => ({ value: c, label: c }))]}
        />
        <SelectField
          label={t("role.client")}
          name="cl"
          value={f.client_id ?? ""}
          onChange={(v) => setF({ ...f, client_id: v || undefined })}
          options={[{ value: "", label: t("common.all") }, ...clients.map((c) => ({ value: c.id, label: short(c.name) }))]}
        />
        <div className="ftotal">
          <div className="small muted">{t("charge.totalRemaining", { n: rows.length })}</div>
          <div className="sum">{remaining}</div>
        </div>
      </div>
      <Card>
        <ChargesTable list={rows} onOpen={(c) => setOpen(c.id)} onPay={admin ? (c) => setPaying(c) : undefined} />
      </Card>
      <ChargeDialog me={me} id={open} onClose={() => setOpen(null)} />
      {admin && (
        <>
          <PayDialog open={paying !== null} charge={paying === "pick" ? null : paying} onClose={() => setPaying(null)} />
          <NewChargeDialog open={adding} onClose={() => setAdding(false)} />
        </>
      )}
    </>
  );
}

function ClientCharges({ me }: { me: Me }) {
  const { data } = useCharges({ status: "all" });
  const { data: history = [] } = usePaymentHistory();
  const [open, setOpen] = useState<string | null>(null);
  const rows = data?.rows ?? [];
  const unpaid = rows.filter((c) => c.status !== "cancelled" && c.remaining > 0);
  const year = todayIso().slice(0, 4);
  const thisYear = history.filter((h) => h.date.startsWith(year));
  return (
    <>
      <Head title={t("nav.payments")} sub={t("charge.clientLead")} />
      <div className="kpis">
        <Kpi label={t("today.openBalance")} sub={t("today.unpaid", { n: unpaid.length })}>
          <CurrencyLines totals={sumByCurrency(unpaid, (c) => [c.currency, c.remaining])} empty={t("today.noDebt")} />
        </Kpi>
        <Kpi label={t("charge.paidThisYear")} sub={t("today.payments", { n: thisYear.length })} tone="ok">
          <CurrencyLines totals={sumByCurrency(thisYear, (h) => [h.currency, h.kind === "refund" ? -h.amount : h.amount])} />
        </Kpi>
      </div>
      <div className="stackv">
        <Card title={t("charge.clientCharges")}>
          <ChargesTable list={rows} showClient={false} onOpen={(c) => setOpen(c.id)} />
        </Card>
        <Card title={t("charge.history")}>
          {history.length ? (
            <div className="tw">
              <table className="stack">
                <thead>
                  <tr>
                    <th>{t("common.date")}</th>
                    <th>{t("charge.clientCharge")}</th>
                    <th className="num">{t("money.amount")}</th>
                  </tr>
                </thead>
                <tbody>
                  {history.map((h, i) => (
                    <tr key={i}>
                      <td data-l={t("common.date")} className="nw">
                        {fd(h.date)}
                      </td>
                      <td data-l={t("charge.clientCharge")}>
                        {chargeTitle({ description: h.description, period: null })}{" "}
                        {h.kind === "refund" && <Badge tone="wa">{t("charge.refund")}</Badge>}
                      </td>
                      <td className="num" data-l={t("money.amount")}>
                        <b>
                          {h.kind === "refund" ? "− " : ""}
                          {formatMinor(h.amount, h.currency)}
                        </b>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : (
            <Empty>{t("today.noPayments")}</Empty>
          )}
        </Card>
      </div>
      <ChargeDialog me={me} id={open} onClose={() => setOpen(null)} />
    </>
  );
}
