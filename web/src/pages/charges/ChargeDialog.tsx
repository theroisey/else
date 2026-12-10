import { useState } from "react";
import { faCheck, faCircleInfo, faPlus, faRotateLeft } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useCharge, useWrite, type Charge } from "../../api/money";
import { formatMinor } from "../../money";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { useLast } from "../../ui/useLast";
import { Icon } from "../../ui/Icon";
import { useToast } from "../../ui/Toast";
import { Cav, ChargeBadge, chargeTitle, fd, roleOf, useErrorToast } from "../common";
import { PayDialog } from "./PayDialog";
import { RefundDialog } from "./RefundDialog";
import { t } from "../../i18n";

/** Demo `A.charge`: summary, payments and refunds, and admin actions. */
export function ChargeDialog({ me, id, onClose }: { me: Me; id: string | null; onClose: () => void }) {
  const { data } = useCharge(id);
  // Open only once this id has loaded; keep the last charge while the dialog animates closed.
  const live = id && data?.id === id ? data : null;
  const ch = useLast(live);
  const admin = roleOf(me) === "admin" && !me.view_as;
  const toast = useToast();
  const fail = useErrorToast();
  const cancel = useWrite<object, Charge>("POST");
  const [paying, setPaying] = useState(false);
  const [refunding, setRefunding] = useState(false);
  if (!ch)
    return (
      <Dialog open={false} title="" onClose={onClose}>
        {null}
      </Dialog>
    );
  const entries = ch.entries ?? [];
  const doCancel = async () => {
    try {
      cancel.fresh();
      await cancel.run(`/api/charges/${ch.id}/cancel`, {});
      onClose();
      toast(t("charge.cancelledToast"));
    } catch (e) {
      fail(e);
    }
  };
  return (
    <>
      <Dialog
        open={!!live && !paying && !refunding}
        title={chargeTitle(ch)}
        onClose={onClose}
        footer={
          admin ? (
            <>
              {ch.net_paid === 0 && ch.status !== "cancelled" && (
                <Button variant="ghost" className="danger" onClick={doCancel}>
                  {t("charge.cancel")}
                </Button>
              )}
              {ch.net_paid > 0 && (
                <Button onClick={() => setRefunding(true)}>
                  <Icon icon={faRotateLeft} />
                  {t("charge.refund")}
                </Button>
              )}
              {ch.remaining > 0 && (
                <Button variant="pri" onClick={() => setPaying(true)}>
                  <Icon icon={faPlus} />
                  {t("today.enterPayment")}
                </Button>
              )}
            </>
          ) : undefined
        }
      >
        <div className="subj">
          <Cav name={ch.client_name} />
          <div className="subj-t">
            <div className="t">{ch.client_name}</div>
            <div className="d">
              Vade {fd(ch.due_date)} · <ChargeBadge status={ch.status} due={ch.due_date} />
            </div>
          </div>
        </div>
        <div className="summary">
          <div>
            <span>{t("money.amount")}</span>
            <b>{formatMinor(ch.amount, ch.currency)}</b>
          </div>
          <div>
            <span>{t("charge.paidAmount")}</span>
            <b>{formatMinor(ch.net_paid, ch.currency)}</b>
          </div>
          <div>
            <span>{t("money.remaining")}</span>
            <b>{formatMinor(ch.remaining, ch.currency)}</b>
          </div>
        </div>
        <div className="card flat">
          <header className="ch">
            <h2>{t("nav.payments")}</h2>
          </header>
          {entries.length ? (
            <ul className="rows">
              {entries.map((p) => (
                <li key={p.id}>
                  <div className="lm">
                    <span className={`ico ${p.kind === "refund" ? "ico-wa" : "ico-ok"}`}>
                      <Icon icon={p.kind === "refund" ? faRotateLeft : faCheck} />
                    </span>
                    <div>
                      <div className="t">{p.kind === "refund" ? t("charge.refund") : t("charge.payment")}</div>
                      <div className="d">
                        {fd(p.date)}
                        {p.reason ? ` · ${p.reason}` : ""}
                      </div>
                    </div>
                  </div>
                  <b className="num">
                    {p.kind === "refund" ? "− " : ""}
                    {formatMinor(p.amount, ch.currency)}
                  </b>
                </li>
              ))}
            </ul>
          ) : (
            <div className="empty">{t("charge.noPaymentsYet")}</div>
          )}
        </div>
        {admin && (
          <p className="note">
            <Icon icon={faCircleInfo} />
            <span>{t("charge.appendOnly")}</span>
          </p>
        )}
      </Dialog>
      {admin && (
        <>
          <PayDialog
            open={!!live && paying}
            charge={ch}
            onClose={() => {
              setPaying(false);
              onClose();
            }}
          />
          <RefundDialog
            charge={live && refunding ? ch : null}
            onClose={() => {
              setRefunding(false);
              onClose();
            }}
          />
        </>
      )}
    </>
  );
}
