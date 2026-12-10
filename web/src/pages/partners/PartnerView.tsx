import { faCircleInfo } from "@fortawesome/free-solid-svg-icons";
import type { PartnerDetail } from "../../api/money";
import { formatMinor } from "../../money";
import { Badge } from "../../ui/Badge";
import { Icon } from "../../ui/Icon";
import { Kpi } from "../../ui/Kpi";
import { Card, fd, ServiceBadge } from "../common";
import { t } from "../../i18n";

/** Balance wording per sign (demo `partnerView`). */
export function balanceText(balance: number, own: boolean) {
  if (balance === 0) return t("partner.settled");
  if (balance > 0) return own ? t("partner.roiseyPaysYou") : t("partner.roiseyOwes");
  return own ? t("partner.youPayRoisey") : t("partner.partnerOwes");
}

/** Demo `partnerView`: balance and earning per currency, shared services and the ledger. */
export function PartnerView({ p, own }: { p: PartnerDetail; own: boolean }) {
  return (
    <>
      <div className="kpis">
        {p.balances.map((b) => (
          <Kpi
            key={`b${b.currency}`}
            label={own ? t("today.yourBalance", { cur: b.currency }) : t("partner.balanceIn", { cur: b.currency })}
            sub={balanceText(b.balance, own)}
            tone="ac"
          >
            <div className="cu">{formatMinor(Math.abs(b.balance), b.currency)}</div>
          </Kpi>
        ))}
        {p.balances.map((b) => (
          <Kpi
            key={`e${b.currency}`}
            label={t("partner.earningIn", { cur: b.currency })}
            sub={
              t("partner.paidOut", { amount: formatMinor(b.paid_out, b.currency) }) +
              (b.paid_in ? ` · ${t("partner.paidIn", { amount: formatMinor(b.paid_in, b.currency) })}` : "")
            }
            bar={b.earning > 0 ? Math.min(100, (b.paid_out / b.earning) * 100) : 0}
          >
            <div>{formatMinor(b.earning, b.currency)}</div>
          </Kpi>
        ))}
      </div>
      <div className="stackv">
        <Card title={t("partner.sharedServices")}>
          <div className="tw">
            <table className="stack">
              <thead>
                <tr>
                  <th>{t("role.client")}</th>
                  <th>{t("service.service")}</th>
                  <th className="num">{t("partner.serviceAmount")}</th>
                  <th className="num">{t("partner.shareCol")}</th>
                  <th>{t("common.status")}</th>
                </tr>
              </thead>
              <tbody>
                {p.services.map((s, i) => (
                  <tr key={i}>
                    <td data-l={t("role.client")}>
                      <b>{s.client_name}</b>
                    </td>
                    <td data-l={t("service.service")}>{s.name}</td>
                    <td className="num" data-l={t("money.amount")}>
                      {formatMinor(s.amount, s.currency)}
                      {s.frequency === "monthly" && <div className="sub">{t("partner.monthlyLower")}</div>}
                    </td>
                    <td className="num" data-l={t("partner.shareCol")}>
                      <b>{formatMinor(s.partner_share, s.currency)}</b>
                      <div className="sub">%{Math.round((s.partner_share * 100) / s.amount)}</div>
                    </td>
                    <td data-l={t("common.status")}>
                      {s.former ? <Badge>{t("partner.handedOver")}</Badge> : <ServiceBadge status={s.status} />}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Card>
        <Card title={t("partner.ledger")}>
          <div className="note ledger-note">
            <Icon icon={faCircleInfo} />
            <span>{t("partner.formula")}</span>
          </div>
          <div className="tw">
            <table className="stack">
              <thead>
                <tr>
                  <th>{t("common.date")}</th>
                  <th>{t("common.description")}</th>
                  <th className="num">{t("partner.earning")}</th>
                  <th className="num">{t("charge.payment")}</th>
                </tr>
              </thead>
              <tbody>
                {p.lines.map((l, i) => {
                  const move = l.kind === "to_partner" || l.kind === "to_roisey";
                  return (
                    <tr key={i}>
                      <td data-l={t("common.date")} className="nw muted">
                        {fd(l.date)}
                      </td>
                      <td data-l={t("common.description")}>
                        <b>
                          {move
                            ? l.kind === "to_partner"
                              ? t("partner.toPartner")
                              : t("partner.toRoisey")
                            : `${l.client_name} · ${l.description}`}
                        </b>
                        <div className="sub">
                          {move
                            ? l.description || t("partner.move")
                            : `${l.kind === "refund" ? t("partner.clientRefund") : t("partner.clientPayment")} ${formatMinor(l.amount, l.currency)}`}
                        </div>
                      </td>
                      <td className="num pos" data-l={t("partner.earning")}>
                        <b>{l.earning ? `${l.earning > 0 ? "+ " : "− "}${formatMinor(Math.abs(l.earning), l.currency)}` : ""}</b>
                      </td>
                      <td className="num" data-l={t("charge.payment")}>
                        <b>{l.moved ? formatMinor(Math.abs(l.moved), l.currency) : ""}</b>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </Card>
      </div>
    </>
  );
}
