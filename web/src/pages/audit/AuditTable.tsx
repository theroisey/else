import { faClockRotateLeft } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useAudit } from "../../api/surfaces";
import { Button } from "../../ui/Button";
import { Empty } from "../../ui/Empty";
import { Av, when } from "../common";
import { auditText } from "./labels";

/** Demo `auditTable`: time, who and what, newest first; "Daha fazla" loads older rows. */
export function AuditTable({ me, clientId }: { me: Me; clientId?: string }) {
  const q = useAudit(clientId);
  const rows = q.data?.pages.flatMap((p) => p.items) ?? [];
  if (q.isPending) return null;
  if (!rows.length) return <Empty icon={faClockRotateLeft}>Kayıt bulunmuyor.</Empty>;
  return (
    <>
      <div className="tw">
        <table className="stack">
          <thead>
            <tr>
              <th>Zaman</th>
              <th>Kim</th>
              <th>Ne oldu</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((a) => {
              const who = a.actor_name ?? "Sistem";
              return (
                <tr key={a.id}>
                  <td data-l="Zaman" className="nw muted">
                    {when(a.at, me.timezone)}
                  </td>
                  <td data-l="Kim">
                    <span className="cellu">
                      <Av name={who} sm />
                      {a.view_as_name ? `${who} (${a.view_as_name} olarak)` : who}
                    </span>
                  </td>
                  <td data-l="Ne oldu">{auditText(a)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {q.hasNextPage && (
        <div className="cb">
          <Button size="sm" disabled={q.isFetchingNextPage} onClick={() => q.fetchNextPage()}>
            Daha fazla
          </Button>
        </div>
      )}
    </>
  );
}
