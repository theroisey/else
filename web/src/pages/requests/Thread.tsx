import { faArrowRotateLeft, faCheck } from "@fortawesome/free-solid-svg-icons";
import type { RequestDetail, RequestItem, SysEvent } from "../../api/requests";
import { t } from "../../i18n";
import { Badge } from "../../ui/Badge";
import { Button } from "../../ui/Button";
import { FileChips } from "../../ui/FileChips";
import { Icon } from "../../ui/Icon";
import { Av, daysBetween, fd, todayIso } from "../common";

/** A system event in the active locale (demo `sysMsg` texts). */
export function eventText(e: SysEvent | null): string {
  if (!e) return "";
  switch (e.e) {
    case "status":
      return t("ev.status", { s: t(`req.status.${e.s}`) });
    case "assigned":
      return t("ev.assigned", { u: e.u });
    case "unassigned":
      return t("ev.unassigned");
    case "handover":
      return e.to === "partner" ? t("ev.toPartner", { u: e.u }) : t("ev.toDev");
    case "approved":
      return t("ev.approved", { u: e.u });
    case "auto_approved":
      return t("ev.autoApproved");
    case "revision":
      return t("ev.revision");
    case "cancelled":
      return t("ev.cancelled", { u: e.u });
  }
}

const roleLabel = (r: "admin" | "partner" | "client") => (r === "admin" ? "Roisey" : t(r === "partner" ? "role.partner" : "role.client"));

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
          <Badge tone="ac">{t("req.delivery")}</Badge>
          <span style={{ marginLeft: "auto" }}>{fd(m.created_at)}</span>
        </div>
        <p style={{ margin: 0, lineHeight: 1.6, whiteSpace: "pre-wrap" }}>{m.body}</p>
        <FileChips files={m.files} />
        {m.delivery_result === "approved" ? (
          <p style={{ margin: "12px 0 0" }}>
            <Badge tone="ok">{t("req.approvedBadge")}</Badge>
          </p>
        ) : m.delivery_result === "revision" ? (
          <p style={{ margin: "12px 0 0" }}>
            <Badge tone="wa">{t("ev.revision")}</Badge>
          </p>
        ) : (
          pending &&
          q.requester_side && (
            <>
              <div className="acts" style={{ marginTop: 14 }}>
                <Button variant="pri" disabled={busy} onClick={onApprove}>
                  <Icon icon={faCheck} />
                  {t("req.approve")}
                </Button>
                <Button disabled={busy} onClick={onRevise}>
                  <Icon icon={faArrowRotateLeft} />
                  {t("req.revise")}
                </Button>
              </div>
              {days != null && (
                <p className="small muted" style={{ margin: "10px 0 0" }}>
                  {days > 0
                    ? t("req.autoIn", { days })
                    : t("req.autoToday")}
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
            {m.author_role && <span className="rl">{roleLabel(m.author_role)}</span>}
          </span>
          <span>{fd(m.created_at)}</span>
        </div>
        {m.body && <p>{m.body}</p>}
        <FileChips files={m.files} />
      </div>
    </div>
  );
}
