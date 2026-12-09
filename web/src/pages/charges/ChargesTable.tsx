import { faReceipt } from "@fortawesome/free-solid-svg-icons";
import type { Charge } from "../../api/money";
import { formatMinor } from "../../money";
import { Button } from "../../ui/Button";
import { Empty } from "../../ui/Empty";
import { ChargeBadge, chargeTitle, fd, short } from "../common";

/** Demo `chargeTable`. */
export function ChargesTable({
  list,
  showClient = true,
  onOpen,
  onPay,
}: {
  list: Charge[];
  showClient?: boolean;
  onOpen: (c: Charge) => void;
  onPay?: (c: Charge) => void;
}) {
  if (!list.length) return <Empty icon={faReceipt}>Kayıt bulunmuyor.</Empty>;
  return (
    <div className="tw">
      <table className="stack">
        <thead>
          <tr>
            <th>Vade</th>
            {showClient && <th>Müşteri</th>}
            <th>Açıklama</th>
            <th className="num">Tutar</th>
            <th className="num">Kalan</th>
            <th>Durum</th>
            {onPay && <th />}
          </tr>
        </thead>
        <tbody>
          {list.map((c) => (
            <tr key={c.id} className="click" onClick={() => onOpen(c)}>
              <td data-l="Vade" className="nw">
                {fd(c.due_date)}
              </td>
              {showClient && (
                <td data-l="Müşteri">
                  <b>{short(c.client_name)}</b>
                </td>
              )}
              <td data-l="Açıklama">{chargeTitle(c)}</td>
              <td className="num" data-l="Tutar">
                {formatMinor(c.amount, c.currency)}
                {c.net_paid > 0 && c.net_paid < c.amount && <div className="sub">{formatMinor(c.net_paid, c.currency)} ödendi</div>}
              </td>
              <td className="num" data-l="Kalan">
                <b>{c.remaining ? formatMinor(c.remaining, c.currency) : "—"}</b>
              </td>
              <td data-l="Durum">
                <ChargeBadge status={c.status} due={c.due_date} />
              </td>
              {onPay && (
                <td className="num">
                  {c.remaining > 0 && (
                    <Button
                      size="sm"
                      onClick={(e) => {
                        e.stopPropagation();
                        onPay(c);
                      }}
                    >
                      Ödeme gir
                    </Button>
                  )}
                </td>
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
