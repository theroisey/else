import { faCircleInfo } from "@fortawesome/free-solid-svg-icons";
import type { PartnerDetail } from "../../api/money";
import { formatMinor } from "../../money";
import { Badge } from "../../ui/Badge";
import { Icon } from "../../ui/Icon";
import { Kpi } from "../../ui/Kpi";
import { Card, fd, ServiceBadge, short } from "../common";

/** Balance wording per sign (demo `partnerView`). */
export function balanceText(balance: number, own: boolean) {
  if (balance === 0) return "Hesap denk";
  if (balance > 0) return own ? "Roisey size ödeyecek" : "Roisey borçlu";
  return own ? "Roisey’e ödenecek" : "Ortak borçlu";
}

/** Demo `partnerView`: balance and earning per currency, shared services and the ledger. */
export function PartnerView({ p, own }: { p: PartnerDetail; own: boolean }) {
  return (
    <>
      <div className="kpis">
        {p.balances.map((b) => (
          <Kpi key={`b${b.currency}`} label={`${own ? "Bakiyeniz" : "Bakiye"} · ${b.currency}`} sub={balanceText(b.balance, own)} tone="ac">
            <div className="cu">{formatMinor(Math.abs(b.balance), b.currency)}</div>
          </Kpi>
        ))}
        {p.balances.map((b) => (
          <Kpi
            key={`e${b.currency}`}
            label={`Kazanç · ${b.currency}`}
            sub={`Ödenen ${formatMinor(b.paid_out, b.currency)}${b.paid_in ? ` · gelen ${formatMinor(b.paid_in, b.currency)}` : ""}`}
            bar={b.earning > 0 ? Math.min(100, (b.paid_out / b.earning) * 100) : 0}
          >
            <div>{formatMinor(b.earning, b.currency)}</div>
          </Kpi>
        ))}
      </div>
      <div className="stackv">
        <Card title="Ortak hizmetler">
          <div className="tw">
            <table className="stack">
              <thead>
                <tr>
                  <th>Müşteri</th>
                  <th>Hizmet</th>
                  <th className="num">Hizmet tutarı</th>
                  <th className="num">Pay</th>
                  <th>Durum</th>
                </tr>
              </thead>
              <tbody>
                {p.services.map((s, i) => (
                  <tr key={i}>
                    <td data-l="Müşteri">
                      <b>{short(s.client_name)}</b>
                    </td>
                    <td data-l="Hizmet">{s.name}</td>
                    <td className="num" data-l="Tutar">
                      {formatMinor(s.amount, s.currency)}
                      {s.frequency === "monthly" && <div className="sub">aylık</div>}
                    </td>
                    <td className="num" data-l="Pay">
                      <b>{formatMinor(s.partner_share, s.currency)}</b>
                      <div className="sub">%{Math.round((s.partner_share * 100) / s.amount)}</div>
                    </td>
                    <td data-l="Durum">
                      {s.former ? <Badge>Devredildi</Badge> : <ServiceBadge status={s.status} />}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Card>
        <Card title="Hesap hareketleri">
          <div className="note ledger-note">
            <Icon icon={faCircleInfo} />
            <span>Müşteri ödedikçe kazanç kendiliğinden yazılır: ödenen tutar × pay ÷ hizmet tutarı.</span>
          </div>
          <div className="tw">
            <table className="stack">
              <thead>
                <tr>
                  <th>Tarih</th>
                  <th>Açıklama</th>
                  <th className="num">Kazanç</th>
                  <th className="num">Ödeme</th>
                </tr>
              </thead>
              <tbody>
                {p.lines.map((l, i) => {
                  const move = l.kind === "to_partner" || l.kind === "to_roisey";
                  return (
                    <tr key={i}>
                      <td data-l="Tarih" className="nw muted">
                        {fd(l.date)}
                      </td>
                      <td data-l="Açıklama">
                        <b>{move ? (l.kind === "to_partner" ? "Roisey → ortak" : "Ortak → Roisey") : `${short(l.client_name)} · ${l.description}`}</b>
                        <div className="sub">
                          {move
                            ? l.description || "Hesap ödemesi"
                            : `${l.kind === "refund" ? "Müşteriye iade" : "Müşteri ödemesi"} ${formatMinor(l.amount, l.currency)}`}
                        </div>
                      </td>
                      <td className="num pos" data-l="Kazanç">
                        <b>{l.earning ? `${l.earning > 0 ? "+ " : "− "}${formatMinor(Math.abs(l.earning), l.currency)}` : ""}</b>
                      </td>
                      <td className="num" data-l="Ödeme">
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
