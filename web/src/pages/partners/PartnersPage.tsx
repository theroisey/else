import { useState } from "react";
import { useNavigate } from "react-router";
import { faPlus } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { usePartners } from "../../api/money";
import { formatMinor } from "../../money";
import { Badge } from "../../ui/Badge";
import { Button } from "../../ui/Button";
import { Empty } from "../../ui/Empty";
import { Icon } from "../../ui/Icon";
import { Av, Card, Head, short } from "../common";
import { MoveDialog } from "./MoveDialog";

/** Demo `P.partners`. Inviting partners stays on the users page (Plan 1). */
export function PartnersPage(_: { me: Me }) {
  const { data: partners = [] } = usePartners();
  const nav = useNavigate();
  const [moving, setMoving] = useState(false);
  return (
    <>
      <Head title="Ortaklar" sub="Bakiye: ortağın kazancı, eksi Roisey’in ona ödediği, artı ortağın Roisey’e ödediği.">
        <Button variant="pri" onClick={() => setMoving(true)}>
          <Icon icon={faPlus} />
          Hesap ödemesi
        </Button>
      </Head>
      <Card>
        {partners.length ? (
          <div className="tw">
            <table className="stack">
              <thead>
                <tr>
                  <th>Ortak</th>
                  <th>Müşteriler</th>
                  <th className="num">Kazanç</th>
                  <th className="num">Ödenen</th>
                  <th className="num">Bakiye</th>
                </tr>
              </thead>
              <tbody>
                {partners.map((p) => (
                  <tr key={p.id} className="click" onClick={() => nav(`/partners/${p.id}`)}>
                    <td data-l="Ortak">
                      <span className="cellu">
                        <Av name={p.name} role="partner" />
                        <span>
                          <b>{p.name}</b>
                          <div className="sub">{p.email}</div>
                        </span>
                      </span>
                    </td>
                    <td data-l="Müşteriler">{p.clients.map(short).join(", ")}</td>
                    <td className="num" data-l="Hak edilen">
                      {p.balances.map((b) => (
                        <div key={b.currency}>{formatMinor(b.earning, b.currency)}</div>
                      ))}
                    </td>
                    <td className="num" data-l="Ödenen">
                      {p.balances.map((b) => (
                        <div key={b.currency}>{formatMinor(b.paid_out - b.paid_in, b.currency)}</div>
                      ))}
                    </td>
                    <td className="num" data-l="Bakiye">
                      {p.balances.map((b) => (
                        <div key={b.currency}>
                          <b>{formatMinor(Math.abs(b.balance), b.currency)}</b>{" "}
                          <span className="bal-bd">
                            <Badge tone={b.balance === 0 ? "ok" : b.balance > 0 ? "ac" : "wa"}>
                              {b.balance === 0 ? "Denk" : b.balance > 0 ? "Roisey borçlu" : "Ortak borçlu"}
                            </Badge>
                          </span>
                        </div>
                      ))}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <Empty>Ortak yok.</Empty>
        )}
      </Card>
      <MoveDialog open={moving} onClose={() => setMoving(false)} />
    </>
  );
}
