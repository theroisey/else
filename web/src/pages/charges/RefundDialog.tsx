import { useEffect, useMemo, useState } from "react";
import { faCircleExclamation, faCircleInfo, faRotateLeft } from "@fortawesome/free-solid-svg-icons";
import { useWrite, type Charge } from "../../api/money";
import { exponentOf, formatMinor, parseMinor } from "../../money";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { useLast } from "../../ui/useLast";
import { Icon } from "../../ui/Icon";
import { MoneyField, SelectField, TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { Cav, chargeTitle, fd, todayIso, useErrorToast } from "../common";
import { t } from "../../i18n";

/** Demo `A.refund`. A refund belongs to one payment; the newest refundable payment is preselected. */
export function RefundDialog({ charge: subject, onClose }: { charge: Charge | null; onClose: () => void }) {
  // Keep the last charge while the dialog animates closed.
  const charge = useLast(subject);
  const toast = useToast();
  const fail = useErrorToast();
  const w = useWrite<object, Charge>("POST");
  const payments = useMemo(() => {
    const entries = charge?.entries ?? [];
    return entries
      .filter((e) => e.kind === "payment")
      .map((p) => ({
        ...p,
        left: p.amount - entries.filter((r) => r.kind === "refund" && r.payment_id === p.id).reduce((s, r) => s + r.amount, 0),
      }))
      .filter((p) => p.left > 0)
      .reverse();
  }, [charge]);
  const [picked, setPicked] = useState("");
  const [amount, setAmount] = useState("");
  const [reason, setReason] = useState("");
  const [date, setDate] = useState(todayIso());
  const freshId = w.fresh;
  useEffect(() => {
    if (charge) {
      freshId();
      setAmount("");
      setReason("");
      setPicked("");
    }
  }, [charge, freshId]);
  if (!charge)
    return (
      <Dialog open={false} title="" onClose={onClose}>
        {null}
      </Dialog>
    );
  const payment = payments.find((p) => p.id === picked) ?? payments[0];

  const submit = async () => {
    if (!payment) return toast(t("charge.nothingToRefund"), faCircleExclamation);
    const a = parseMinor(amount, exponentOf(charge.currency));
    if (a == null || a > BigInt(payment.left)) return toast(t("err.exceeds_payment"), faCircleExclamation);
    if (!reason.trim()) return toast(t("err.reason_required"), faCircleExclamation);
    try {
      await w.run(`/api/payments/${payment.id}/refunds`, { refunded_on: date, amount: Number(a), reason: reason.trim() });
      onClose();
      toast(t("act.refund.created"), faRotateLeft);
    } catch (e) {
      fail(e);
    }
  };

  return (
    <Dialog
      open={!!subject}
      title={t("charge.enterRefund")}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="pri" disabled={w.pending} onClick={submit}>
            {t("charge.saveRefund")}
          </Button>
        </>
      }
    >
      <div className="subj">
        <Cav name={charge.client_name} />
        <div className="subj-t">
          <div className="t">{chargeTitle(charge)}</div>
          <div className="d">Ödenen {formatMinor(charge.net_paid, charge.currency)}</div>
        </div>
      </div>
      {payments.length > 1 && (
        <SelectField
          label={t("charge.payment")}
          name="p"
          value={payment?.id ?? ""}
          onChange={setPicked}
          options={payments.map((p) => ({ value: p.id, label: `${fd(p.date)} · ${formatMinor(p.left, charge.currency)}` }))}
        />
      )}
      <div className="grid2">
        <MoneyField label={t("charge.refundAmount")} value={amount} onChange={setAmount} required />
        <TextField label={t("common.date")} type="date" value={date} onChange={setDate} max={todayIso()} />
      </div>
      <TextField label={t("charge.reason")} value={reason} onChange={setReason} required />
      <p className="note">
        <Icon icon={faCircleInfo} />
        <span>{t("charge.refundNote")}</span>
      </p>
    </Dialog>
  );
}
