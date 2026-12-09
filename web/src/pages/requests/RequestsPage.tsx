import { useState } from "react";
import { useNavigate } from "react-router";
import { faPlus } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useRequests, type ReqFilter, type RequestRow } from "../../api/requests";
import { t, type Key } from "../../i18n";
import { Button } from "../../ui/Button";
import { Empty } from "../../ui/Empty";
import { Icon } from "../../ui/Icon";
import { Seg } from "../../ui/Seg";
import { Av, Card, fd, Head, roleOf, short } from "../common";
import { ReqBadge } from "./labels";
import { NewRequestDialog } from "./NewRequestDialog";

const SEGMENTS: Record<"admin" | "partner" | "client", [ReqFilter, Key][]> = {
  client: [
    ["open", "req.f.open"],
    ["approval", "req.f.approval"],
    ["done", "req.f.done"],
    ["all", "common.all"],
  ],
  partner: [
    ["open", "req.f.open"],
    ["mine", "req.f.mine"],
    ["dev", "req.f.inDev"],
    ["done", "req.f.done"],
    ["all", "common.all"],
  ],
  admin: [
    ["open", "req.f.open"],
    ["unassigned", "req.f.unassigned"],
    ["dev", "req.software"],
    ["partner", "nav.partners"],
    ["done", "req.f.done"],
    ["all", "common.all"],
  ],
};

const SUB: Record<"admin" | "partner" | "client", Key> = {
  client: "req.leadClient",
  partner: "req.leadPartner",
  admin: "req.leadAdmin",
};

/** Demo `P.requests`. */
export function RequestsPage({ me }: { me: Me }) {
  const role = roleOf(me);
  const [filter, setFilter] = useState<ReqFilter>("open");
  const [adding, setAdding] = useState(false);
  const { data } = useRequests(filter);
  const counts = data?.counts;
  return (
    <>
      <Head title={t("nav.requests")} sub={t(SUB[role])}>
        <Button variant="pri" onClick={() => setAdding(true)}>
          <Icon icon={faPlus} />
          {t("req.new")}
        </Button>
      </Head>
      <Seg items={SEGMENTS[role].map(([id, label]) => [id, t(label), counts?.[id]])} value={filter} onChange={setFilter} />
      <Card>
        <RequestTable list={data?.rows ?? []} showClient={role !== "client"} />
      </Card>
      <NewRequestDialog open={adding} me={me} onClose={() => setAdding(false)} />
    </>
  );
}

/** Demo `reqTable`. */
export function RequestTable({ list, showClient = true }: { list: RequestRow[]; showClient?: boolean }) {
  const nav = useNavigate();
  if (!list.length) return <Empty>{t("req.none")}</Empty>;
  return (
    <div className="tw">
      <table className="stack">
        <thead>
          <tr>
            <th>{t("req.request")}</th>
            {showClient && <th>{t("role.client")}</th>}
            <th>{t("req.to")}</th>
            <th>{t("common.status")}</th>
            <th>{t("req.assignee")}</th>
            <th className="num">{t("req.lastActivity")}</th>
          </tr>
        </thead>
        <tbody>
          {list.map((r) => (
            <tr key={r.id} className="click" onClick={() => nav(`/requests/${r.id}`)}>
              <td data-l={t("req.request")}>
                <b>{r.title}</b>
                {r.unread > 0 && <span className="udot" aria-label={t("req.unread")} />}
                <div className="sub">
                  #{r.number} · {t(`req.type.${r.type}`)}
                  {r.priority === "urgent" && (
                    <>
                      {" · "}
                      <span className="neg">{t("req.priority.urgent")}</span>
                    </>
                  )}
                </div>
              </td>
              {showClient && <td data-l={t("role.client")}>{short(r.client_name)}</td>}
              <td data-l={t("req.to")}>{r.target === "dev" ? t("req.dev") : r.partner_name}</td>
              <td data-l={t("common.status")}>
                <ReqBadge status={r.status} />
              </td>
              <td data-l={t("req.assignee")}>
                {r.assignee_name ? (
                  <span className="cellu">
                    <Av name={r.assignee_name} sm />
                    {r.assignee_name}
                  </span>
                ) : (
                  <span className="muted">{t("req.unassigned")}</span>
                )}
              </td>
              <td data-l={t("req.lastActivity")} className="num muted">
                {fd(r.last_at)}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
