import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import { faInbox, faPen, faPlus } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useCharges, useClient, useServices } from "../../api/money";
import { formatMinor } from "../../money";
import { Button } from "../../ui/Button";
import { CurrencyLines } from "../../ui/CurrencyLines";
import { Empty } from "../../ui/Empty";
import { Icon } from "../../ui/Icon";
import { Kpi } from "../../ui/Kpi";
import { Seg } from "../../ui/Seg";
import { ServiceDialog } from "../services/ServiceDialog";
import { NewServiceDialog } from "../services/NewServiceDialog";
import { ServicesTable } from "../services/ServicesTable";
import { Back, Card, Head, roleOf } from "../common";
import { NewClientDialog } from "./ClientsPage";
import { ClientChargesTab, ClientPayButton } from "../charges/ClientChargesTab";
import { useRequests } from "../../api/requests";
import { FilesTable } from "../files/FilesTable";
import { ClientTasksTab } from "../tasks/ClientTasksTab";
import { RequestTable } from "../requests/RequestsPage";
import { NewRequestDialog } from "../requests/NewRequestDialog";
import { ReqBadge } from "../requests/labels";
import { ClientUsersTab } from "../users/ClientUsersTab";
import { AuditTable } from "../audit/AuditTable";
import { t } from "../../i18n";

type Tab = "ozet" | "hizmet" | "borc" | "talep" | "gorev" | "dosya" | "kisi" | "gecmis";

/** Demo `P.client`. */
export function ClientPage({ me }: { me: Me }) {
  const { id = "" } = useParams();
  const role = roleOf(me);
  const { data: c } = useClient(id);
  const { data: services = [] } = useServices(id);
  const { data: open } = useCharges({ client_id: id });
  const [tab, setTab] = useState<Tab>("ozet");
  const [editing, setEditing] = useState(false);
  const [adding, setAdding] = useState(false);
  const [managing, setManaging] = useState<string | null>(null);
  const [opening, setOpening] = useState(false);
  const { data: reqs } = useRequests("all");
  const nav = useNavigate();
  if (!c) return null;
  const clientReqs = (reqs?.rows ?? []).filter((r) => r.client_id === c.id);
  const openReqs = clientReqs.filter((r) => r.status !== "done" && r.status !== "cancelled");
  const tabs: [Tab, string][] = [
    ["ozet", t("nav.summary")],
    ["hizmet", t("nav.services")],
    ["borc", t("nav.charges")],
    ["talep", t("nav.requests")],
    ...(role !== "client" ? ([["gorev", t("nav.tasks")]] as [Tab, string][]) : []),
    ["dosya", t("nav.files")],
    ...(role === "admin"
      ? ([
          ["kisi", t("nav.users")],
          ["gecmis", t("client.history")],
        ] as [Tab, string][])
      : []),
  ];
  const openRows = open?.rows ?? [];
  const overdueCount = openRows.filter((r) => r.status === "overdue").length;
  return (
    <>
      <Back to="/clients" label={role === "admin" ? t("nav.clients") : t("nav.myClients")} />
      <Head title={c.name}>
        {role === "admin" && (
          <>
            <Button onClick={() => setEditing(true)}>
              <Icon icon={faPen} />
              {t("common.edit")}
            </Button>
            <ClientPayButton clientId={c.id} />
          </>
        )}
      </Head>
      <Seg items={tabs} value={tab} onChange={setTab} />
      <div>
        {tab === "ozet" && (
          <>
            <div className="kpis">
              <Kpi
                label={role === "partner" ? t("client.openBalanceShared") : t("today.openBalance")}
                sub={t("today.openCharges", { n: openRows.length })}
              >
                <CurrencyLines totals={c.open} />
              </Kpi>
              <Kpi
                label={t("today.overdue")}
                sub={t("today.charges", { n: overdueCount })}
                tone="da"
                bar={openRows.length ? (overdueCount / openRows.length) * 100 : 0}
              >
                <CurrencyLines totals={c.overdue} />
              </Kpi>
              <Kpi label={t("client.activeServices")} sub={t("client.ofServices", { n: services.length })} tone="ac">
                <div>{services.filter((s) => s.status === "active").length}</div>
              </Kpi>
            </div>
            <div className="grid2c">
              <Card title={t("nav.services")}>
                {services.length ? (
                  <ul className="rows">
                    {services.map((s) => (
                      <li key={s.id}>
                        <div>
                          <div className="t">{s.name}</div>
                          <div className="d">
                            {s.frequency === "monthly" ? t("service.monthly") : t("service.once")}
                            {role === "admin" && s.current.partner_name ? ` · ${s.current.partner_name}` : ""}
                          </div>
                        </div>
                        <b className="num">{formatMinor(s.current.amount, s.current.currency)}</b>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <Empty>{t("service.none")}</Empty>
                )}
              </Card>
              <Card title={t("today.openRequests")}>
                {openReqs.length ? (
                  <ul className="rows">
                    {openReqs.map((r) => (
                      <li key={r.id} className="click" onClick={() => nav(`/requests/${r.id}`)}>
                        <div style={{ minWidth: 0 }}>
                          <div className="t">{r.title}</div>
                          <div className="d">
                            #{r.number} · {r.target === "dev" ? t("req.software") : t("role.partner")}
                          </div>
                        </div>
                        <ReqBadge status={r.status} />
                      </li>
                    ))}
                  </ul>
                ) : (
                  <Empty icon={faInbox}>{t("client.noOpenRequests")}</Empty>
                )}
              </Card>
            </div>
          </>
        )}
        {tab === "hizmet" && (
          <>
            <Card>
              <ServicesTable list={services} role={role} showClient={false} onManage={setManaging} />
            </Card>
            {role === "admin" && (
              <p className="below">
                <Button onClick={() => setAdding(true)}>
                  <Icon icon={faPlus} />
                  {t("service.add")}
                </Button>
              </p>
            )}
          </>
        )}
        {tab === "borc" && <ClientChargesTab me={me} clientId={c.id} />}
        {tab === "talep" && (
          <>
            <Card>
              <RequestTable list={clientReqs} showClient={false} />
            </Card>
            <p className="below">
              <Button onClick={() => setOpening(true)}>
                <Icon icon={faPlus} />
                {t("client.openRequest")}
              </Button>
            </p>
          </>
        )}
        {tab === "gorev" && role !== "client" && <ClientTasksTab me={me} clientId={c.id} />}
        {tab === "kisi" && role === "admin" && <ClientUsersTab me={me} clientId={c.id} />}
        {tab === "gecmis" && role === "admin" && (
          <Card>
            <AuditTable me={me} clientId={c.id} />
          </Card>
        )}
        {tab === "dosya" && (
          <Card>
            <FilesTable clientId={c.id} />
          </Card>
        )}
      </div>
      <NewRequestDialog open={opening} me={me} clientId={c.id} onClose={() => setOpening(false)} />
      {role === "admin" && (
        <>
          <NewClientDialog key={c.id + String(editing)} open={editing} onClose={() => setEditing(false)} client={c} />
          <NewServiceDialog open={adding} onClose={() => setAdding(false)} clientId={c.id} />
          <ServiceDialog id={managing} onClose={() => setManaging(null)} />
        </>
      )}
    </>
  );
}
