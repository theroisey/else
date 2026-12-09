import { faLayerGroup } from "@fortawesome/free-solid-svg-icons";
import type { Role } from "../../api/client";
import type { Service } from "../../api/money";
import { formatMinor } from "../../money";
import { Button } from "../../ui/Button";
import { Empty } from "../../ui/Empty";
import { Av, fd, ServiceBadge, short } from "../common";
import { t } from "../../i18n";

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
  if (!list.length) return <Empty icon={faLayerGroup}>{t("service.noneTable")}</Empty>;
  return (
    <div className="tw">
      <table className="stack">
        <thead>
          <tr>
            {showClient && <th>{t("role.client")}</th>}
            <th>{t("service.service")}</th>
            <th className="num">{t("money.amount")}</th>
            {role !== "client" && (
              <>
                <th>{t("role.partner")}</th>
                <th className="num">{t("partner.shareCol")}</th>
              </>
            )}
            <th>{t("service.start")}</th>
            <th>{t("common.status")}</th>
            {role === "admin" && <th />}
          </tr>
        </thead>
        <tbody>
          {list.map((s) => (
            <tr key={s.id}>
              {showClient && (
                <td data-l={t("role.client")}>
                  <b>{short(s.client_name)}</b>
                </td>
              )}
              <td data-l={t("service.service")}>
                {s.name}
                <div className="sub">{s.frequency === "monthly" ? t("service.monthly") : t("service.once")}</div>
              </td>
              <td className="num" data-l={t("money.amount")}>
                <b>{formatMinor(s.current.amount, s.current.currency)}</b>
              </td>
              {role !== "client" && (
                <>
                  <td data-l={t("role.partner")}>
                    {s.current.partner_name ? (
                      <span className="cellu">
                        <Av name={s.current.partner_name} role="partner" sm />
                        {s.current.partner_name}
                      </span>
                    ) : (
                      <span className="muted">—</span>
                    )}
                  </td>
                  <td className="num" data-l={t("partner.shareCol")}>
                    {s.current.partner_name ? (
                      formatMinor(s.current.partner_share ?? 0, s.current.currency)
                    ) : (
                      <span className="muted">—</span>
                    )}
                  </td>
                </>
              )}
              <td data-l={t("service.start")} className="nw">
                {fd(s.start_date)}
              </td>
              <td data-l={t("common.status")}>
                <ServiceBadge status={s.status} />
              </td>
              {role === "admin" && (
                <td className="num">
                  <Button size="sm" onClick={() => onManage(s.id)}>
                    {t("service.manage")}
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
