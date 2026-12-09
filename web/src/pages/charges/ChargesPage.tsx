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

const STATUS = [
  ["open", "Açık olanlar"],
  ["overdue", "Vadesi geçen"],
  ["partial", "Kısmen ödenen"],
  ["pending", "Bekleyen"],
  ["paid", "Ödenen"],
  ["cancelled", "İptal"],
  ["all", "Tümü"],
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
  const remaining = (data?.remaining ?? []).map((t) => formatMinor(t.amount, t.currency)).join("  ·  ") || "—";
  return (
    <>
      <Head title="Borç ve ödemeler" sub="Aylık borçlar her ayın 1’inde kendiliğinden oluşur; vade aynı gündür.">
        {admin && (
          <>
            <Button onClick={() => setAdding(true)}>
              <Icon icon={faPlus} />
              Elle borç
            </Button>
            <Button variant="pri" onClick={() => setPaying("pick")}>
              <Icon icon={faPlus} />
              Ödeme gir
            </Button>
          </>
        )}
      </Head>
      <div className="filters">
        <SelectField
          label="Durum"
          name="st"
          value={f.status ?? "open"}
          onChange={(v) => setF({ ...f, status: v })}
          options={STATUS.map(([value, label]) => ({ value, label }))}
        />
        <SelectField
          label="Para birimi"
          name="cur"
          value={f.currency ?? ""}
          onChange={(v) => setF({ ...f, currency: v || undefined })}
          options={[{ value: "", label: "Tümü" }, ...SELECTABLE.map((c) => ({ value: c, label: c }))]}
        />
        <SelectField
          label="Müşteri"
          name="cl"
          value={f.client_id ?? ""}
          onChange={(v) => setF({ ...f, client_id: v || undefined })}
          options={[{ value: "", label: "Tümü" }, ...clients.map((c) => ({ value: c.id, label: short(c.name) }))]}
        />
        <div className="ftotal">
          <div className="small muted">{rows.length} kayıt · toplam kalan</div>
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
      <Head title="Ödemeler" sub="Borçlarınız ve yaptığınız ödemeler." />
      <div className="kpis">
        <Kpi label="Açık bakiye" sub={`${unpaid.length} ödenmemiş borç`}>
          <CurrencyLines totals={sumByCurrency(unpaid, (c) => [c.currency, c.remaining])} empty="Borcunuz yok" />
        </Kpi>
        <Kpi label="Bu yıl ödenen" sub={`${thisYear.length} ödeme`} tone="ok">
          <CurrencyLines totals={sumByCurrency(thisYear, (h) => [h.currency, h.kind === "refund" ? -h.amount : h.amount])} />
        </Kpi>
      </div>
      <div className="stackv">
        <Card title="Borçlar">
          <ChargesTable list={rows} showClient={false} onOpen={(c) => setOpen(c.id)} />
        </Card>
        <Card title="Ödeme geçmişi">
          {history.length ? (
            <div className="tw">
              <table className="stack">
                <thead>
                  <tr>
                    <th>Tarih</th>
                    <th>Borç</th>
                    <th className="num">Tutar</th>
                  </tr>
                </thead>
                <tbody>
                  {history.map((h, i) => (
                    <tr key={i}>
                      <td data-l="Tarih" className="nw">
                        {fd(h.date)}
                      </td>
                      <td data-l="Borç">
                        {chargeTitle({ description: h.description, period: null })} {h.kind === "refund" && <Badge tone="wa">İade</Badge>}
                      </td>
                      <td className="num" data-l="Tutar">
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
            <Empty>Ödeme yok.</Empty>
          )}
        </Card>
      </div>
      <ChargeDialog me={me} id={open} onClose={() => setOpen(null)} />
    </>
  );
}
