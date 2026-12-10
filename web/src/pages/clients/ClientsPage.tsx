import { useEffect, useState } from "react";
import { useNavigate } from "react-router";
import { faBuilding, faPlus } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useClients, useServices, useWrite, type Client } from "../../api/money";
import { Badge } from "../../ui/Badge";
import { Button } from "../../ui/Button";
import { CurrencyText } from "../../ui/CurrencyLines";
import { Dialog } from "../../ui/Dialog";
import { Empty } from "../../ui/Empty";
import { TextField } from "../../ui/Form";
import { Icon } from "../../ui/Icon";
import { useToast } from "../../ui/Toast";
import { Av, Card, Cav, Head, roleOf, useErrorToast } from "../common";
import { t } from "../../i18n";

/** Demo `P.clients`. */
export function ClientsPage({ me }: { me: Me }) {
  const role = roleOf(me);
  const nav = useNavigate();
  const { data: clients = [] } = useClients();
  const { data: services = [] } = useServices();
  const [adding, setAdding] = useState(false);
  const sub = role === "partner" ? t("client.partnerLead") : t("client.count", { n: clients.length });
  return (
    <>
      <Head title={role === "admin" ? t("nav.clients") : t("nav.myClients")} sub={sub}>
        {role === "admin" && (
          <Button variant="pri" onClick={() => setAdding(true)}>
            <Icon icon={faPlus} />
            {t("client.new")}
          </Button>
        )}
      </Head>
      <Card>
        {clients.length ? (
          <div className="tw">
            <table className="stack">
              <thead>
                <tr>
                  <th>{t("client.name")}</th>
                  <th>{t("nav.services")}</th>
                  {role === "admin" && <th>{t("role.partner")}</th>}
                  <th className="num">{t("today.openBalance")}</th>
                  <th>{t("common.status")}</th>
                  <th className="num">{t("client.openRequestsCol")}</th>
                </tr>
              </thead>
              <tbody>
                {clients.map((c) => (
                  <Row
                    key={c.id}
                    c={c}
                    admin={role === "admin"}
                    services={services.filter((s) => s.client_id === c.id)}
                    onOpen={() => nav(`/clients/${c.id}`)}
                  />
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <Empty icon={faBuilding}>{t("client.none")}</Empty>
        )}
      </Card>
      {role === "admin" && <NewClientDialog open={adding} onClose={() => setAdding(false)} />}
    </>
  );
}

function Row({
  c,
  admin,
  services,
  onOpen,
}: {
  c: Client;
  admin: boolean;
  services: ReturnType<typeof useServices>["data"] & object;
  onOpen: () => void;
}) {
  const partners = [...new Set(services.map((s) => s.current?.partner_name).filter((p): p is string => !!p))];
  return (
    <tr className="click" onClick={onOpen}>
      <td data-l={t("client.nameShort")}>
        <span className="cellu">
          <Cav name={c.name} />
          <b>{c.name}</b>
        </span>
      </td>
      <td data-l={t("nav.services")} className="muted">
        {t("client.serviceCount", { n: services.length })}
      </td>
      {admin && (
        <td data-l={t("role.partner")}>
          {partners.length ? (
            <span className="cellu">
              {partners.map((p) => (
                <Av key={p} name={p} role="partner" sm />
              ))}
              {partners.length === 1 ? partners[0] : ""}
            </span>
          ) : (
            <span className="muted">—</span>
          )}
        </td>
      )}
      <td className="num" data-l={t("today.openBalance")}>
        <b>
          <CurrencyText totals={c.open} />
        </b>
      </td>
      <td data-l={t("common.status")}>
        {c.archived ? (
          <Badge>{t("client.archived")}</Badge>
        ) : c.overdue.length ? (
          <Badge tone="da">{t("client.late")}</Badge>
        ) : services.some((s) => s.status === "active") ? (
          <Badge tone="ok">{t("client.regular")}</Badge>
        ) : (
          <Badge>{t("client.inactive")}</Badge>
        )}
      </td>
      <td className="num" data-l={t("client.openRequestsCol")}>
        {c.open_requests || <span className="muted">—</span>}
      </td>
    </tr>
  );
}

/** Demo `A.newClient` and `A.editClient`. */
export function NewClientDialog({ open, onClose, client }: { open: boolean; onClose: () => void; client?: Client }) {
  const [name, setName] = useState(client?.name ?? "");
  // Each opening starts from the saved name; the dialog stays mounted to animate closed.
  const savedName = client?.name ?? "";
  useEffect(() => {
    if (open) setName(savedName);
  }, [open, savedName]);
  const nav = useNavigate();
  const toast = useToast();
  const fail = useErrorToast();
  const w = useWrite<{ name: string }, Client>(client ? "PATCH" : "POST");
  const submit = async () => {
    try {
      const out = await w.run(client ? `/api/clients/${client.id}` : "/api/clients", { name });
      onClose();
      if (client) toast("Kaydedildi");
      else {
        toast(t("act.client.created"));
        nav(`/clients/${out.id}`);
      }
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title={client ? t("client.edit") : t("client.new")}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="pri" disabled={w.pending} onClick={submit}>
            {client ? t("common.save") : t("client.add")}
          </Button>
        </>
      }
    >
      <TextField label={t("client.name")} value={name} onChange={setName} required placeholder={t("client.namePlaceholder")} />
    </Dialog>
  );
}
