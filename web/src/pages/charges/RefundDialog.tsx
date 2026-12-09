import { useEffect, useMemo, useState } from "react";
import { faCircleExclamation, faCircleInfo, faRotateLeft } from "@fortawesome/free-solid-svg-icons";
import { useWrite, type Charge } from "../../api/money";
import { exponentOf, formatMinor, parseMinor } from "../../money";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Icon } from "../../ui/Icon";
import { MoneyField, SelectField, TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { Cav, chargeTitle, fd, todayIso, useErrorToast } from "../common";

/** Demo `A.refund`. A refund belongs to one payment; the newest refundable payment is preselected. */
export function RefundDialog({ charge, onClose }: { charge: Charge | null; onClose: () => void }) {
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
  if (!charge) return <Dialog open={false} title="" onClose={onClose}>{null}</Dialog>;
  const payment = payments.find((p) => p.id === picked) ?? payments[0];

  const submit = async () => {
    if (!payment) return toast("İade edilecek ödeme yok", faCircleExclamation);
    const a = parseMinor(amount, exponentOf(charge.currency));
    if (a == null || a > BigInt(payment.left)) return toast("İade, ödenen tutarı aşamaz", faCircleExclamation);
    if (!reason.trim()) return toast("İade sebebini yazın", faCircleExclamation);
    try {
      await w.run(`/api/payments/${payment.id}/refunds`, { refunded_on: date, amount: Number(a), reason: reason.trim() });
      onClose();
      toast("İade kaydedildi", faRotateLeft);
    } catch (e) {
      fail(e);
    }
  };

  return (
    <Dialog
      open
      title="İade gir"
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Vazgeç</Button>
          <Button variant="pri" disabled={w.pending} onClick={submit}>
            İadeyi kaydet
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
          label="Ödeme"
          name="p"
          value={payment?.id ?? ""}
          onChange={setPicked}
          options={payments.map((p) => ({ value: p.id, label: `${fd(p.date)} · ${formatMinor(p.left, charge.currency)}` }))}
        />
      )}
      <div className="grid2">
        <MoneyField label="İade tutarı" value={amount} onChange={setAmount} required />
        <TextField label="Tarih" type="date" value={date} onChange={setDate} max={todayIso()} />
      </div>
      <TextField label="Sebep" value={reason} onChange={setReason} required />
      <p className="note">
        <Icon icon={faCircleInfo} />
        <span>İade, ortağın kazancından da kendiliğinden düşülür.</span>
      </p>
    </Dialog>
  );
}
