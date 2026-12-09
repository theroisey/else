import { faClockRotateLeft } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useAudit } from "../../api/surfaces";
import { Button } from "../../ui/Button";
import { Empty } from "../../ui/Empty";
import { Av, when } from "../common";
import { auditText } from "./labels";
import { t } from "../../i18n";

/** Demo `auditTable`: time, who and what, newest first; "Daha fazla" loads older rows. */
export function AuditTable({ me, clientId }: { me: Me; clientId?: string }) {
  const q = useAudit(clientId);
  const rows = q.data?.pages.flatMap((p) => p.items) ?? [];
  if (q.isPending) return null;
  if (!rows.length) return <Empty icon={faClockRotateLeft}>{t("audit.none")}</Empty>;
  return (
    <>
      <div className="tw">
        <table className="stack">
          <thead>
            <tr>
              <th>{t("audit.time")}</th>
              <th>{t("audit.who")}</th>
              <th>{t("audit.what")}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((a) => {
              const who = a.actor_name ?? t("audit.system");
              return (
                <tr key={a.id}>
                  <td data-l={t("audit.time")} className="nw muted">
                    {when(a.at, me.timezone)}
                  </td>
                  <td data-l={t("audit.who")}>
                    <span className="cellu">
                      <Av name={who} sm />
                      {a.view_as_name ? t("audit.asUser", { who, as: a.view_as_name }) : who}
                    </span>
                  </td>
                  <td data-l={t("audit.what")}>{auditText(a)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {q.hasNextPage && (
        <div className="cb">
          <Button size="sm" disabled={q.isFetchingNextPage} onClick={() => q.fetchNextPage()}>
            {t("audit.more")}
          </Button>
        </div>
      )}
    </>
  );
}
