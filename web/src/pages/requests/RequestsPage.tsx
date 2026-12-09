import { useState } from "react";
import { useNavigate } from "react-router";
import { faPlus } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import {
  useRequests,
  type ReqFilter,
  type RequestRow,
} from "../../api/requests";
import { t } from "../../i18n";
import { Button } from "../../ui/Button";
import { Empty } from "../../ui/Empty";
import { Icon } from "../../ui/Icon";
import { Seg } from "../../ui/Seg";
import { Av, Card, fd, Head, roleOf, short } from "../common";
import { ReqBadge } from "./labels";
import { NewRequestDialog } from "./NewRequestDialog";

const SEGMENTS: Record<"admin" | "partner" | "client", [ReqFilter, string][]> =
  {
    client: [
      ["open", "Açık"],
      ["approval", "Onayınızda"],
      ["done", "Tamamlanan"],
      ["all", "Tümü"],
    ],
    partner: [
      ["open", "Açık"],
      ["mine", "Size gelen"],
      ["dev", "Yazılımda"],
      ["done", "Tamamlanan"],
      ["all", "Tümü"],
    ],
    admin: [
      ["open", "Açık"],
      ["unassigned", "Atanmamış"],
      ["dev", "Yazılım"],
      ["partner", "Ortaklar"],
      ["done", "Tamamlanan"],
      ["all", "Tümü"],
    ],
  };

const SUB = {
  client: "Ortağınıza ya da yazılım ekibine yazın, dosya gönderin.",
  partner: "Müşterilerinizin tüm talepleri.",
  admin: "Tüm müşteri talepleri.",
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
      <Head title="Talepler" sub={SUB[role]}>
        <Button variant="pri" onClick={() => setAdding(true)}>
          <Icon icon={faPlus} />
          Yeni talep
        </Button>
      </Head>
      <Seg
        items={SEGMENTS[role].map(([id, label]) => [id, label, counts?.[id]])}
        value={filter}
        onChange={setFilter}
      />
      <Card>
        <RequestTable list={data?.rows ?? []} showClient={role !== "client"} />
      </Card>
      <NewRequestDialog
        open={adding}
        me={me}
        onClose={() => setAdding(false)}
      />
    </>
  );
}

/** Demo `reqTable`. */
export function RequestTable({
  list,
  showClient = true,
}: {
  list: RequestRow[];
  showClient?: boolean;
}) {
  const nav = useNavigate();
  if (!list.length) return <Empty>Talep bulunmuyor.</Empty>;
  return (
    <div className="tw">
      <table className="stack">
        <thead>
          <tr>
            <th>Talep</th>
            {showClient && <th>Müşteri</th>}
            <th>Kime</th>
            <th>Durum</th>
            <th>Atanan</th>
            <th className="num">Son hareket</th>
          </tr>
        </thead>
        <tbody>
          {list.map((r) => (
            <tr
              key={r.id}
              className="click"
              onClick={() => nav(`/requests/${r.id}`)}
            >
              <td data-l="Talep">
                <b>{r.title}</b>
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
              {showClient && <td data-l="Müşteri">{short(r.client_name)}</td>}
              <td data-l="Kime">
                {r.target === "dev" ? t("req.dev") : r.partner_name}
              </td>
              <td data-l="Durum">
                <ReqBadge status={r.status} />
              </td>
              <td data-l="Atanan">
                {r.assignee_name ? (
                  <span className="cellu">
                    <Av name={r.assignee_name} sm />
                    {r.assignee_name}
                  </span>
                ) : (
                  <span className="muted">{t("req.unassigned")}</span>
                )}
              </td>
              <td data-l="Son hareket" className="num muted">
                {fd(r.last_at)}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
