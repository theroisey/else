import { faReceipt } from "@fortawesome/free-solid-svg-icons";
import type { Charge } from "../../api/money";
import { formatMinor } from "../../money";
import { Button } from "../../ui/Button";
import { Empty } from "../../ui/Empty";
import { ChargeBadge, chargeTitle, fd, short } from "../common";
import { t } from "../../i18n";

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
  if (!list.length) return <Empty icon={faReceipt}>{t("audit.none")}</Empty>;
  return (
    <div className="tw">
      <table className="stack">
        <thead>
          <tr>
            <th>{t("charge.due")}</th>
            {showClient && <th>{t("role.client")}</th>}
            <th>{t("common.description")}</th>
            <th className="num">{t("money.amount")}</th>
            <th className="num">{t("money.remaining")}</th>
            <th>{t("common.status")}</th>
            {onPay && <th />}
          </tr>
        </thead>
        <tbody>
          {list.map((c) => (
            <tr key={c.id} className="click" onClick={() => onOpen(c)}>
              <td data-l={t("charge.due")} className="nw">
                {fd(c.due_date)}
              </td>
              {showClient && (
                <td data-l={t("role.client")}>
                  <b>{short(c.client_name)}</b>
                </td>
              )}
              <td data-l={t("common.description")}>{chargeTitle(c)}</td>
              <td className="num" data-l={t("money.amount")}>
                {formatMinor(c.amount, c.currency)}
                {c.net_paid > 0 && c.net_paid < c.amount && (
                  <div className="sub">{t("charge.paidPart", { amount: formatMinor(c.net_paid, c.currency) })}</div>
                )}
              </td>
              <td className="num" data-l={t("money.remaining")}>
                <b>{c.remaining ? formatMinor(c.remaining, c.currency) : "—"}</b>
              </td>
              <td data-l={t("common.status")}>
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
                      {t("today.enterPayment")}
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
