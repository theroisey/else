import { useState, type ReactNode } from "react";
import { useNavigate } from "react-router";
import { useQuery } from "@tanstack/react-query";
import {
  faArrowDownLong,
  faArrowRight,
  faCheck,
  faClock,
  faFileInvoice,
  faHandshake,
  faInbox,
  faPlus,
  faRotateLeft,
  faWallet,
} from "@fortawesome/free-solid-svg-icons";
import { api, type Me } from "../../api/client";
import { useCharges, usePartner, usePartners, usePaymentHistory, type Charge, type HistoryEntry } from "../../api/money";
import { useRequests, type RequestRow } from "../../api/requests";
import { useReminders, useTasks } from "../../api/work";
import { formatMinor, sumByCurrency, type Total } from "../../money";
import { Button } from "../../ui/Button";
import { CurrencyLines } from "../../ui/CurrencyLines";
import { Empty } from "../../ui/Empty";
import { Icon } from "../../ui/Icon";
import { Kpi } from "../../ui/Kpi";
import { ChargeDialog } from "../charges/ChargeDialog";
import { ChargesTable } from "../charges/ChargesTable";
import { PayDialog } from "../charges/PayDialog";
import { Card, Cav, chargeTitle, daysBetween, fd, Head, MONTHS, roleOf, short, todayIso } from "../common";
import { balanceText } from "../partners/PartnerView";
import { NewRequestDialog } from "../requests/NewRequestDialog";
import { ReqBadge } from "../requests/labels";
import { ReminderRows } from "../tasks/ReminderRows";
import { TaskRows } from "../tasks/TaskRows";

const DAYS = ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"];
/** Demo `dayName`: "Çarşamba, 9 Aralık 2026". */
export function dayName(iso: string) {
  const [y, m, d] = iso.split("-").map(Number);
  return `${DAYS[new Date(y, m - 1, d).getDay()]}, ${d} ${MONTHS[m - 1]} ${y}`;
}

const WAITING = new Set(["new", "review", "info", "approval"]);
const remaining = (list: Charge[]): Total[] => sumByCurrency(list, (c) => [c.currency, c.remaining]);
const net = (list: HistoryEntry[]): Total[] => sumByCurrency(list, (h) => [h.currency, h.kind === "refund" ? -h.amount : h.amount]);

/** "3 ödeme · 1 iade": refunds are counted on their own, not as payments. */
const payCount = (list: HistoryEntry[]) => {
  const refunds = list.filter((h) => h.kind === "refund").length;
  const text = `${list.length - refunds} ödeme`;
  return refunds ? `${text} · ${refunds} iade` : text;
};

/** Demo `more()`: a link to the full page. */
function More({ to }: { to: string }) {
  const nav = useNavigate();
  return (
    <button type="button" className="lnk" onClick={() => nav(to)}>
      Tümü
      <Icon icon={faArrowRight} />
    </button>
  );
}

/** Demo `reqRows`. */
function RequestRows({ list }: { list: RequestRow[] }) {
  const nav = useNavigate();
  if (!list.length) return <Empty>Talep bulunmuyor.</Empty>;
  return (
    <ul className="rows">
      {list.map((r) => (
        <li key={r.id} className="click" onClick={() => nav(`/requests/${r.id}`)}>
          <div className="lm">
            <Cav name={r.client_name} />
            <div style={{ minWidth: 0 }}>
              <div className="t">{r.title}</div>
              <div className="d">
                #{r.number} · {short(r.client_name)} · {r.target === "dev" ? "Yazılım" : "Ortak"}
              </div>
            </div>
          </div>
          <ReqBadge status={r.status} />
        </li>
      ))}
    </ul>
  );
}

/** Demo admin card `Vadesi geçen ödemeler`: oldest five with days overdue. */
function OverdueRows({ list, onOpen }: { list: Charge[]; onOpen: (c: Charge) => void }) {
  const today = todayIso();
  if (!list.length) return <Empty icon={faCheck}>Vadesi geçen ödeme yok.</Empty>;
  const top = [...list].sort((a, b) => a.due_date.localeCompare(b.due_date)).slice(0, 5);
  return (
    <ul className="rows">
      {top.map((c) => (
        <li key={c.id} className="click" onClick={() => onOpen(c)}>
          <div className="lm">
            <Cav name={c.client_name} />
            <div style={{ minWidth: 0 }}>
              <div className="t">{short(c.client_name)}</div>
              <div className="d">{chargeTitle(c)}</div>
            </div>
          </div>
          <div className="num">
            <b className="neg">{formatMinor(c.remaining, c.currency)}</b>
            <div className="small muted">{daysBetween(c.due_date, today)} gün</div>
          </div>
        </li>
      ))}
    </ul>
  );
}

function Layout({ left, right }: { left: ReactNode; right: ReactNode }) {
  return (
    <div className="grid2c">
      <div className="stackv">{left}</div>
      <div className="stackv">{right}</div>
    </div>
  );
}

/** Demo `P.today`: the start screen for each role. */
export function TodayPage({ me }: { me: Me }) {
  const role = roleOf(me);
  if (role === "admin") return <AdminToday me={me} />;
  if (role === "partner") return <PartnerToday me={me} />;
  return <ClientToday me={me} />;
}

function AdminToday({ me }: { me: Me }) {
  const today = todayIso();
  const month = today.slice(0, 7);
  const readOnly = !!me.view_as;
  const { data: open } = useCharges({ status: "open" });
  const { data: over } = useCharges({ status: "overdue" });
  const { data: pays = [] } = useQuery({
    queryKey: ["payments", month],
    queryFn: () => api<HistoryEntry[]>("GET", `/api/payments?month=${month}`),
  });
  const { data: partners = [] } = usePartners();
  const { data: reqs } = useRequests("open");
  const { data: tasks = [] } = useTasks();
  const { data: reminders = [] } = useReminders();
  const [openCharge, setOpenCharge] = useState<string | null>(null);
  const [paying, setPaying] = useState(false);
  const [asking, setAsking] = useState(false);
  const openRows = open?.rows ?? [];
  const overRows = over?.rows ?? [];
  const balances = partners.flatMap((p) => p.balances);
  const owe = sumByCurrency(balances, (b) => [b.currency, b.balance > 0 ? b.balance : 0]);
  const due = sumByCurrency(balances, (b) => [b.currency, b.balance < 0 ? -b.balance : 0]);
  const waiting = (reqs?.rows ?? []).filter((r) => WAITING.has(r.status));
  const todays = tasks.filter((t) => !t.done && t.due_date != null && t.due_date <= today);
  return (
    <>
      <Head title={`Günaydın, ${short(me.name)}`} sub={dayName(today)}>
        {!readOnly && (
          <>
            <Button onClick={() => setAsking(true)}>
              <Icon icon={faPlus} />
              Talep
            </Button>
            <Button variant="pri" onClick={() => setPaying(true)}>
              <Icon icon={faPlus} />
              Ödeme gir
            </Button>
          </>
        )}
      </Head>
      <div className="kpis">
        <Kpi icon={faArrowDownLong} label="Müşterilerden alınacak" sub={`${openRows.length} açık borç`}>
          <CurrencyLines totals={open?.remaining ?? []} />
        </Kpi>
        <Kpi
          icon={faClock}
          label="Vadesi geçen"
          sub={`${overRows.length} borç gecikmede`}
          tone="da"
          bar={openRows.length ? (overRows.length / openRows.length) * 100 : 0}
        >
          <CurrencyLines totals={over?.remaining ?? []} />
        </Kpi>
        <Kpi icon={faCheck} label={`${MONTHS[Number(today.slice(5, 7)) - 1]} tahsilatı`} sub={payCount(pays)} tone="ok">
          <CurrencyLines totals={net(pays)} />
        </Kpi>
        <Kpi
          icon={faHandshake}
          label="Ortaklara ödenecek"
          sub={due.length ? `Alınacak: ${due.map((t) => formatMinor(t.amount, t.currency)).join(", ")}` : `${partners.length} ortak`}
          tone="ac"
        >
          <CurrencyLines totals={owe} />
        </Kpi>
      </div>
      <Layout
        left={
          <>
            <Card title="Vadesi geçen ödemeler" link={<More to="/charges" />}>
              <OverdueRows list={overRows} onOpen={(c) => setOpenCharge(c.id)} />
            </Card>
            <Card title="Bugünün görevleri" link={<More to="/tasks" />}>
              <TaskRows list={todays} me={me} />
            </Card>
          </>
        }
        right={
          <>
            <Card title="Cevap bekleyen talepler" link={<More to="/requests" />}>
              <RequestRows list={waiting} />
            </Card>
            <Card title="Yaklaşan hatırlatıcılar" link={<More to="/tasks" />}>
              <ReminderRows list={reminders} me={me} />
            </Card>
          </>
        }
      />
      <ChargeDialog me={me} id={openCharge} onClose={() => setOpenCharge(null)} />
      {!readOnly && (
        <>
          <PayDialog open={paying} charge={null} onClose={() => setPaying(false)} />
          <NewRequestDialog open={asking} me={me} onClose={() => setAsking(false)} />
        </>
      )}
    </>
  );
}

function PartnerToday({ me }: { me: Me }) {
  const self = me.view_as?.id ?? me.id;
  const name = me.view_as?.name ?? me.name;
  const readOnly = !!me.view_as;
  const { data: p } = usePartner(self);
  const { data: open } = useCharges({ status: "open" });
  const { data: over } = useCharges({ status: "overdue" });
  const { data: reqs } = useRequests("open");
  const { data: tasks = [] } = useTasks();
  const { data: reminders = [] } = useReminders();
  const [openCharge, setOpenCharge] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);
  const openRows = open?.rows ?? [];
  const overRows = over?.rows ?? [];
  const active = (reqs?.rows ?? []).filter((r) => r.status !== "done" && r.status !== "cancelled");
  return (
    <>
      <Head title={`Günaydın, ${short(name)}`} sub={dayName(todayIso())}>
        {!readOnly && (
          <Button variant="pri" onClick={() => setAsking(true)}>
            <Icon icon={faPlus} />
            Talep
          </Button>
        )}
      </Head>
      <div className="kpis">
        {(p?.balances ?? []).map((b) => (
          <Kpi key={b.currency} icon={faWallet} label={`Bakiyeniz · ${b.currency}`} sub={balanceText(b.balance, true)} tone="ac">
            <div className="cu">{formatMinor(Math.abs(b.balance), b.currency)}</div>
          </Kpi>
        ))}
        <Kpi icon={faArrowDownLong} label="Müşterilerinizden alınacak" sub="Yalnızca ortak hizmetler">
          <CurrencyLines totals={open?.remaining ?? []} />
        </Kpi>
        <Kpi
          icon={faClock}
          label="Vadesi geçen"
          sub={`${overRows.length} borç`}
          tone="da"
          bar={openRows.length ? (overRows.length / openRows.length) * 100 : 0}
        >
          <CurrencyLines totals={over?.remaining ?? []} />
        </Kpi>
      </div>
      <Layout
        left={
          <>
            <Card title="Müşterilerinizin talepleri" link={<More to="/requests" />}>
              <RequestRows list={active} />
            </Card>
            <Card title="Vadesi geçen ödemeler">
              <ChargesTable list={overRows} onOpen={(c) => setOpenCharge(c.id)} />
            </Card>
          </>
        }
        right={
          <>
            <Card title="Görevleriniz" link={<More to="/tasks" />}>
              <TaskRows list={tasks.filter((t) => !t.done && t.assignee_id === self)} me={me} />
            </Card>
            <Card title="Hatırlatıcılarınız">
              <ReminderRows list={reminders.filter((r) => r.owner_id === self)} me={me} />
            </Card>
          </>
        }
      />
      <ChargeDialog me={me} id={openCharge} onClose={() => setOpenCharge(null)} />
      {!readOnly && <NewRequestDialog open={asking} me={me} onClose={() => setAsking(false)} />}
    </>
  );
}

function ClientToday({ me }: { me: Me }) {
  const name = me.view_as?.name ?? me.name;
  const firm = me.view_as?.client_name ?? me.client_name ?? "";
  const readOnly = !!me.view_as;
  const { data } = useCharges({ status: "all" });
  const { data: history = [] } = usePaymentHistory();
  const { data: reqs } = useRequests("all");
  const [openCharge, setOpenCharge] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);
  const rows = data?.rows ?? [];
  const unpaid = rows.filter((c) => c.status !== "cancelled" && c.remaining > 0);
  const over = unpaid.filter((c) => c.status === "overdue");
  const all = (reqs?.rows ?? []).filter((r) => r.status !== "cancelled");
  const active = all.filter((r) => r.status !== "done");
  const approval = active.filter((r) => r.status === "approval").length;
  const last = history.slice(0, 5);
  return (
    <>
      <Head title={`Hoş geldiniz, ${short(name)}`} sub={firm}>
        {!readOnly && (
          <Button variant="pri" onClick={() => setAsking(true)}>
            <Icon icon={faPlus} />
            Yeni talep
          </Button>
        )}
      </Head>
      <div className="kpis">
        <Kpi icon={faFileInvoice} label="Açık bakiye" sub={`${unpaid.length} ödenmemiş borç`}>
          <CurrencyLines totals={remaining(unpaid)} empty="Borcunuz yok" />
        </Kpi>
        <Kpi
          icon={faClock}
          label="Vadesi geçen"
          sub={over.length ? `${over.length} ödeme gecikmede` : "Her şey zamanında"}
          tone={over.length ? "da" : "ok"}
        >
          <CurrencyLines totals={remaining(over)} empty="Yok" />
        </Kpi>
        <Kpi icon={faInbox} label="Açık talepler" sub={`${approval} tanesi onayınızı bekliyor`} tone="ac">
          <div>{active.length}</div>
        </Kpi>
      </div>
      <Layout
        left={
          <Card title="Ödenmemiş borçlar" link={<More to="/charges" />}>
            <ChargesTable list={unpaid} showClient={false} onOpen={(c) => setOpenCharge(c.id)} />
          </Card>
        }
        right={
          <>
            <Card title="Talepleriniz" link={<More to="/requests" />}>
              <RequestRows list={all.slice(0, 5)} />
            </Card>
            <Card title="Son ödemeleriniz">
              {last.length ? (
                <ul className="rows">
                  {last.map((h, i) => (
                    <li key={i}>
                      <div className="lm">
                        {h.kind === "refund" ? (
                          <span className="ico refund" style={{ color: "var(--muted)", background: "var(--sunken)" }}>
                            <Icon icon={faRotateLeft} />
                          </span>
                        ) : (
                          <span className="ico" style={{ color: "var(--ok)", background: "var(--ok-bg)" }}>
                            <Icon icon={faCheck} />
                          </span>
                        )}
                        <div>
                          <div className="t">{h.description}</div>
                          <div className="d">
                            {fd(h.date)}
                            {h.kind === "refund" ? " · iade" : ""}
                          </div>
                        </div>
                      </div>
                      <b className="num">
                        {h.kind === "refund" ? "−" : ""}
                        {formatMinor(h.amount, h.currency)}
                      </b>
                    </li>
                  ))}
                </ul>
              ) : (
                <Empty>Ödeme yok.</Empty>
              )}
            </Card>
          </>
        }
      />
      <ChargeDialog me={me} id={openCharge} onClose={() => setOpenCharge(null)} />
      {!readOnly && <NewRequestDialog open={asking} me={me} onClose={() => setAsking(false)} />}
    </>
  );
}
