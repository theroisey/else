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
import { Placeholder } from "../Placeholder";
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
    ["ozet", "Özet"],
    ["hizmet", "Hizmetler"],
    ["borc", "Borç ve ödemeler"],
    ["talep", "Talepler"],
    ...(role !== "client" ? ([["gorev", "Görevler"]] as [Tab, string][]) : []),
    ["dosya", "Dosyalar"],
    ...(role === "admin"
      ? ([
          ["kisi", "Kullanıcılar"],
          ["gecmis", "Geçmiş"],
        ] as [Tab, string][])
      : []),
  ];
  const openRows = open?.rows ?? [];
  const overdueCount = openRows.filter((r) => r.status === "overdue").length;
  return (
    <>
      <Back to="/clients" label={role === "admin" ? "Müşteriler" : "Müşterilerim"} />
      <Head title={c.name}>
        {role === "admin" && (
          <>
            <Button onClick={() => setEditing(true)}>
              <Icon icon={faPen} />
              Düzenle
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
              <Kpi label={`Açık bakiye${role === "partner" ? " · ortak hizmetler" : ""}`} sub={`${openRows.length} açık borç`}>
                <CurrencyLines totals={c.open} />
              </Kpi>
              <Kpi
                label="Vadesi geçen"
                sub={`${overdueCount} borç`}
                tone="da"
                bar={openRows.length ? (overdueCount / openRows.length) * 100 : 0}
              >
                <CurrencyLines totals={c.overdue} />
              </Kpi>
              <Kpi label="Aktif hizmet" sub={`${services.length} hizmetten`} tone="ac">
                <div>{services.filter((s) => s.status === "active").length}</div>
              </Kpi>
            </div>
            <div className="grid2c">
              <Card title="Hizmetler">
                {services.length ? (
                  <ul className="rows">
                    {services.map((s) => (
                      <li key={s.id}>
                        <div>
                          <div className="t">{s.name}</div>
                          <div className="d">
                            {s.frequency === "monthly" ? "Aylık" : "Tek seferlik"}
                            {role === "admin" && s.current.partner_name ? ` · ${s.current.partner_name}` : ""}
                          </div>
                        </div>
                        <b className="num">{formatMinor(s.current.amount, s.current.currency)}</b>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <Empty>Hizmet yok.</Empty>
                )}
              </Card>
              <Card title="Açık talepler">
                {openReqs.length ? (
                  <ul className="rows">
                    {openReqs.map((r) => (
                      <li key={r.id} className="click" onClick={() => nav(`/requests/${r.id}`)}>
                        <div style={{ minWidth: 0 }}>
                          <div className="t">{r.title}</div>
                          <div className="d">
                            #{r.number} · {r.target === "dev" ? "Yazılım" : "Ortak"}
                          </div>
                        </div>
                        <ReqBadge status={r.status} />
                      </li>
                    ))}
                  </ul>
                ) : (
                  <Empty icon={faInbox}>Açık talep yok.</Empty>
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
                  Hizmet ekle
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
                Talep aç
              </Button>
            </p>
          </>
        )}
        {tab === "gorev" && role !== "client" && <ClientTasksTab me={me} clientId={c.id} />}
        {tab === "kisi" && role === "admin" && <ClientUsersTab me={me} clientId={c.id} />}
        {tab === "dosya" && (
          <Card>
            <FilesTable clientId={c.id} />
          </Card>
        )}
        {!["ozet", "hizmet", "borc", "talep", "gorev", "dosya", "kisi"].includes(tab) && (
          <Placeholder title={tabs.find((x) => x[0] === tab)?.[1] ?? ""} />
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
