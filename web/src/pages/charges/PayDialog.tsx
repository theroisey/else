import { useEffect, useMemo, useState } from "react";
import { faCircleExclamation } from "@fortawesome/free-solid-svg-icons";
import { ApiError } from "../../api/client";
import { useCharges, useWrite, type Charge } from "../../api/money";
import { exponentOf, formatMinor, parseMinor, toInput } from "../../money";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { MoneyField, SelectField, TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { Cav, chargeTitle, short, todayIso, useErrorToast } from "../common";

/**
 * Demo `A.pay` (one charge) and `A.newPay` (pick an open charge, oldest first).
 */
export function PayDialog({
  open,
  charge,
  clientId,
  onClose,
}: {
  open: boolean;
  charge?: Charge | null;
  clientId?: string;
  onClose: () => void;
}) {
  const toast = useToast();
  const fail = useErrorToast();
  const w = useWrite<object, Charge>("POST");
  const picking = !charge;
  const { data: openList } = useCharges(picking && open ? { status: "open", client_id: clientId } : { status: "__none__" });
  const choices = useMemo(
    () => (picking ? [...(openList?.rows ?? [])].sort((a, b) => (a.due_date < b.due_date ? -1 : 1)) : []),
    [picking, openList],
  );
  const [picked, setPicked] = useState("");
  const target = charge ?? choices.find((c) => c.id === picked) ?? choices[0] ?? null;
  const [amount, setAmount] = useState("");
  const [date, setDate] = useState(todayIso());
  const freshId = w.fresh;
  useEffect(() => {
    if (open) {
      freshId();
      setDate(todayIso());
      setAmount(charge ? toInput(charge.remaining, exponentOf(charge.currency)) : "");
    }
  }, [open, charge, freshId]);

  const submit = async () => {
    if (!target) return toast("Açık borç bulunmuyor", faCircleExclamation);
    const a = parseMinor(amount, exponentOf(target.currency));
    if (a == null) return toast("Tutarı kontrol edin", faCircleExclamation);
    if (a > BigInt(target.remaining)) return toast("Ödeme kalan tutarı aşamaz", faCircleExclamation);
    try {
      const out = await w.run(`/api/charges/${target.id}/payments`, { paid_on: date, amount: Number(a) });
      onClose();
      toast(out.partner_id ? "Ödeme kaydedildi · ortağın kazancı güncellendi" : "Ödeme kaydedildi");
    } catch (e) {
      if (e instanceof ApiError && e.code === "exceeds_remaining") return toast("Ödeme kalan tutarı aşamaz", faCircleExclamation);
      fail(e);
    }
  };

  return (
    <Dialog
      open={open}
      title="Ödeme gir"
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Vazgeç</Button>
          <Button variant="pri" disabled={w.pending} onClick={submit}>
            Ödemeyi kaydet
          </Button>
        </>
      }
    >
      {charge ? (
        <div className="subj">
          <Cav name={charge.client_name} />
          <div className="subj-t">
            <div className="t">{chargeTitle(charge)}</div>
            <div className="d">
              {short(charge.client_name)} · kalan <b className="ink">{formatMinor(charge.remaining, charge.currency)}</b>
            </div>
          </div>
        </div>
      ) : (
        <SelectField
          label="Borç"
          name="k"
          value={target?.id ?? ""}
          onChange={setPicked}
          hint="En eski borç en üstte."
          options={choices.map((c) => ({
            value: c.id,
            label: `${short(c.client_name)} · ${chargeTitle(c)} · ${formatMinor(c.remaining, c.currency)}`,
          }))}
        />
      )}
      <div className="grid2">
        <MoneyField label={target && charge ? `Tutar (${target.currency})` : "Tutar"} value={amount} onChange={setAmount} required />
        <TextField label="Ödeme tarihi" type="date" value={date} onChange={setDate} max={todayIso()} required />
      </div>
    </Dialog>
  );
}
