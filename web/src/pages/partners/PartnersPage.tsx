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
import { t } from "../../i18n";

/** Demo `P.partners`. Inviting partners stays on the users page (Plan 1). */
export function PartnersPage(_: { me: Me }) {
  const { data: partners = [] } = usePartners();
  const nav = useNavigate();
  const [moving, setMoving] = useState(false);
  return (
    <>
      <Head title={t("nav.partners")} sub={t("partner.lead")}>
        <Button variant="pri" onClick={() => setMoving(true)}>
          <Icon icon={faPlus} />
          {t("partner.move")}
        </Button>
      </Head>
      <Card>
        {partners.length ? (
          <div className="tw">
            <table className="stack">
              <thead>
                <tr>
                  <th>{t("role.partner")}</th>
                  <th>{t("nav.clients")}</th>
                  <th className="num">{t("partner.earning")}</th>
                  <th className="num">{t("charge.paidAmount")}</th>
                  <th className="num">{t("partner.balance")}</th>
                </tr>
              </thead>
              <tbody>
                {partners.map((p) => (
                  <tr key={p.id} className="click" onClick={() => nav(`/partners/${p.id}`)}>
                    <td data-l={t("role.partner")}>
                      <span className="cellu">
                        <Av name={p.name} role="partner" />
                        <span>
                          <b>{p.name}</b>
                          <div className="sub">{p.email}</div>
                        </span>
                      </span>
                    </td>
                    <td data-l={t("nav.clients")}>{p.clients.map(short).join(", ")}</td>
                    <td className="num" data-l={t("partner.earned")}>
                      {p.balances.map((b) => (
                        <div key={b.currency}>{formatMinor(b.earning, b.currency)}</div>
                      ))}
                    </td>
                    <td className="num" data-l={t("charge.paidAmount")}>
                      {p.balances.map((b) => (
                        <div key={b.currency}>{formatMinor(b.paid_out - b.paid_in, b.currency)}</div>
                      ))}
                    </td>
                    <td className="num" data-l={t("partner.balance")}>
                      {p.balances.map((b) => (
                        <div key={b.currency}>
                          <b>{formatMinor(Math.abs(b.balance), b.currency)}</b>{" "}
                          <span className="bal-bd">
                            <Badge tone={b.balance === 0 ? "ok" : b.balance > 0 ? "ac" : "wa"}>
                              {b.balance === 0 ? t("partner.even") : b.balance > 0 ? t("partner.roiseyOwes") : t("partner.partnerOwes")}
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
          <Empty>{t("partner.none")}</Empty>
        )}
      </Card>
      <MoveDialog open={moving} onClose={() => setMoving(false)} />
    </>
  );
}
