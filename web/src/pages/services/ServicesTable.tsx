import { faLayerGroup } from "@fortawesome/free-solid-svg-icons";
import type { Role } from "../../api/client";
import type { Service } from "../../api/money";
import { formatMinor } from "../../money";
import { Button } from "../../ui/Button";
import { Empty } from "../../ui/Empty";
import { Av, fd, ServiceBadge, short } from "../common";

/** Demo `svcTable`. */
export function ServicesTable({
  list,
  role,
  showClient = true,
  onManage,
}: {
  list: Service[];
  role: Role;
  showClient?: boolean;
  onManage: (id: string) => void;
}) {
  if (!list.length) return <Empty icon={faLayerGroup}>Hizmet bulunmuyor.</Empty>;
  return (
    <div className="tw">
      <table className="stack">
        <thead>
          <tr>
            {showClient && <th>Müşteri</th>}
            <th>Hizmet</th>
            <th className="num">Tutar</th>
            {role !== "client" && (
              <>
                <th>Ortak</th>
                <th className="num">Pay</th>
              </>
            )}
            <th>Başlangıç</th>
            <th>Durum</th>
            {role === "admin" && <th />}
          </tr>
        </thead>
        <tbody>
          {list.map((s) => (
            <tr key={s.id}>
              {showClient && (
                <td data-l="Müşteri">
                  <b>{short(s.client_name)}</b>
                </td>
              )}
              <td data-l="Hizmet">
                {s.name}
                <div className="sub">{s.frequency === "monthly" ? "Aylık" : "Tek seferlik"}</div>
              </td>
              <td className="num" data-l="Tutar">
                <b>{formatMinor(s.current.amount, s.current.currency)}</b>
              </td>
              {role !== "client" && (
                <>
                  <td data-l="Ortak">
                    {s.current.partner_name ? (
                      <span className="cellu">
                        <Av name={s.current.partner_name} role="partner" sm />
                        {s.current.partner_name}
                      </span>
                    ) : (
                      <span className="muted">—</span>
                    )}
                  </td>
                  <td className="num" data-l="Pay">
                    {s.current.partner_name ? formatMinor(s.current.partner_share ?? 0, s.current.currency) : <span className="muted">—</span>}
                  </td>
                </>
              )}
              <td data-l="Başlangıç" className="nw">
                {fd(s.start_date)}
              </td>
              <td data-l="Durum">
                <ServiceBadge status={s.status} />
              </td>
              {role === "admin" && (
                <td className="num">
                  <Button size="sm" onClick={() => onManage(s.id)}>
                    Yönet
                  </Button>
                </td>
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
