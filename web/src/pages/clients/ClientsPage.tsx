import { useState } from "react";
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

/** Demo `P.clients`. */
export function ClientsPage({ me }: { me: Me }) {
  const role = roleOf(me);
  const nav = useNavigate();
  const { data: clients = [] } = useClients();
  const { data: services = [] } = useServices();
  const [adding, setAdding] = useState(false);
  const sub = role === "partner" ? "Ortak olduğunuz hizmetlerin müşterileri." : `${clients.length} müşteri`;
  return (
    <>
      <Head title={role === "admin" ? "Müşteriler" : "Müşterilerim"} sub={sub}>
        {role === "admin" && (
          <Button variant="pri" onClick={() => setAdding(true)}>
            <Icon icon={faPlus} />
            Yeni müşteri
          </Button>
        )}
      </Head>
      <Card>
        {clients.length ? (
          <div className="tw">
            <table className="stack">
              <thead>
                <tr>
                  <th>Ticari unvan</th>
                  <th>Hizmetler</th>
                  {role === "admin" && <th>Ortak</th>}
                  <th className="num">Açık bakiye</th>
                  <th>Durum</th>
                  <th className="num">Açık talep</th>
                </tr>
              </thead>
              <tbody>
                {clients.map((c) => (
                  <Row key={c.id} c={c} admin={role === "admin"} services={services.filter((s) => s.client_id === c.id)} onOpen={() => nav(`/clients/${c.id}`)} />
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <Empty icon={faBuilding}>Müşteri yok.</Empty>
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
      <td data-l="Unvan">
        <span className="cellu">
          <Cav name={c.name} />
          <b>{c.name}</b>
        </span>
      </td>
      <td data-l="Hizmetler" className="muted">
        {services.length} hizmet
      </td>
      {admin && (
        <td data-l="Ortak">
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
      <td className="num" data-l="Açık bakiye">
        <b>
          <CurrencyText totals={c.open} />
        </b>
      </td>
      <td data-l="Durum">
        {c.archived ? (
          <Badge>Arşivde</Badge>
        ) : c.overdue.length ? (
          <Badge tone="da">Gecikme var</Badge>
        ) : services.some((s) => s.status === "active") ? (
          <Badge tone="ok">Düzenli</Badge>
        ) : (
          <Badge>Pasif</Badge>
        )}
      </td>
      <td className="num" data-l="Açık talep">
        {c.open_requests || <span className="muted">—</span>}
      </td>
    </tr>
  );
}

/** Demo `A.newClient` and `A.editClient`. */
export function NewClientDialog({ open, onClose, client }: { open: boolean; onClose: () => void; client?: Client }) {
  const [name, setName] = useState(client?.name ?? "");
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
        toast("Müşteri eklendi");
        nav(`/clients/${out.id}`);
      }
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title={client ? "Müşteriyi düzenle" : "Yeni müşteri"}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Vazgeç</Button>
          <Button variant="pri" disabled={w.pending} onClick={submit}>
            {client ? "Kaydet" : "Müşteriyi ekle"}
          </Button>
        </>
      }
    >
      <TextField label="Ticari unvan" value={name} onChange={setName} required placeholder="Örneğin Lumen Kozmetik Tic. Ltd. Şti." />
    </Dialog>
  );
}
