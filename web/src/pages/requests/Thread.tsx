import { faArrowRotateLeft, faCheck } from "@fortawesome/free-solid-svg-icons";
import type { RequestDetail, RequestItem, SysEvent } from "../../api/requests";
import { t } from "../../i18n";
import { Badge } from "../../ui/Badge";
import { Button } from "../../ui/Button";
import { FileChips } from "../../ui/FileChips";
import { Icon } from "../../ui/Icon";
import { Av, daysBetween, fd, todayIso } from "../common";

/** A system event in Turkish (demo `sysMsg` texts). */
export function eventText(e: SysEvent | null): string {
  if (!e) return "";
  switch (e.e) {
    case "status":
      return `Durum: ${t(`req.status.${e.s}`)}`;
    case "assigned":
      return `${e.u} talebe atandı`;
    case "unassigned":
      return "Atama kaldırıldı";
    case "handover":
      return e.to === "partner" ? `Ortağa devredildi · ${e.u}` : "Yazılım ekibine devredildi";
    case "approved":
      return `${e.u} teslimi onayladı`;
    case "auto_approved":
      return "Teslim kendiliğinden onaylandı";
    case "revision":
      return "Revizyon istendi";
    case "cancelled":
      return `${e.u} talebi iptal etti`;
  }
}

const ROLE_LABEL = {
  admin: "Roisey",
  partner: "Ortak",
  client: "Müşteri",
} as const;

/** Demo `P.request` thread: messages, deliveries and system lines. */
export function Thread({
  q,
  meId,
  onApprove,
  onRevise,
  busy,
}: {
  q: RequestDetail;
  meId: string;
  onApprove: () => void;
  onRevise: () => void;
  busy: boolean;
}) {
  const lastDelivery = [...q.items].reverse().find((i) => i.kind === "delivery");
  return (
    <>
      {q.items.map((m) => (
        <Item
          key={m.id}
          m={m}
          q={q}
          meId={meId}
          pending={m === lastDelivery && q.status === "approval"}
          {...{ onApprove, onRevise, busy }}
        />
      ))}
    </>
  );
}

function Item({
  m,
  q,
  meId,
  pending,
  onApprove,
  onRevise,
  busy,
}: {
  m: RequestItem;
  q: RequestDetail;
  meId: string;
  pending: boolean;
  onApprove: () => void;
  onRevise: () => void;
  busy: boolean;
}) {
  const name = m.author_name ?? "—";
  if (m.kind === "system") {
    return (
      <div className="sys">
        {eventText(m.event)} · {fd(m.created_at)}
      </div>
    );
  }
  if (m.kind === "delivery") {
    // Days left from today, so the line never promises more time than remains.
    const days = q.approval_deadline ? Math.max(0, daysBetween(todayIso(), q.approval_deadline)) : null;
    return (
      <div className="dlv">
        <div className="dt">
          <Av name={name} role={m.author_role ?? undefined} sm />
          <b>{name}</b>
          <Badge tone="ac">Teslim</Badge>
          <span style={{ marginLeft: "auto" }}>{fd(m.created_at)}</span>
        </div>
        <p style={{ margin: 0, lineHeight: 1.6, whiteSpace: "pre-wrap" }}>{m.body}</p>
        <FileChips files={m.files} />
        {m.delivery_result === "approved" ? (
          <p style={{ margin: "12px 0 0" }}>
            <Badge tone="ok">Onaylandı</Badge>
          </p>
        ) : m.delivery_result === "revision" ? (
          <p style={{ margin: "12px 0 0" }}>
            <Badge tone="wa">Revizyon istendi</Badge>
          </p>
        ) : (
          pending &&
          q.requester_side && (
            <>
              <div className="acts" style={{ marginTop: 14 }}>
                <Button variant="pri" disabled={busy} onClick={onApprove}>
                  <Icon icon={faCheck} />
                  Onayla
                </Button>
                <Button disabled={busy} onClick={onRevise}>
                  <Icon icon={faArrowRotateLeft} />
                  Revizyon iste
                </Button>
              </div>
              {days != null && (
                <p className="small muted" style={{ margin: "10px 0 0" }}>
                  {days > 0
                    ? `${days} gün içinde yanıt verilmezse talep kendiliğinden tamamlanır.`
                    : "Yanıt verilmezse talep bugün kendiliğinden tamamlanır."}
                </p>
              )}
            </>
          )
        )}
      </div>
    );
  }
  return (
    <div className={`msg${m.author_id === meId ? " mine" : ""}`}>
      <Av name={name} role={m.author_role ?? undefined} />
      <div className="bubble">
        <div className="mh">
          <span>
            <b>{name}</b>
            {m.author_role && <span className="rl">{ROLE_LABEL[m.author_role]}</span>}
          </span>
          <span>{fd(m.created_at)}</span>
        </div>
        {m.body && <p>{m.body}</p>}
        <FileChips files={m.files} />
      </div>
    </div>
  );
}
