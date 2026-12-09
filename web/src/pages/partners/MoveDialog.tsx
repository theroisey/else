import { useEffect, useState } from "react";
import { faCircleExclamation } from "@fortawesome/free-solid-svg-icons";
import { usePartners, useWrite, type PartnerDetail } from "../../api/money";
import { exponentOf, parseMinor, SELECTABLE } from "../../money";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Choice, currencyOptions, MoneyField, SelectField, TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { todayIso, useErrorToast } from "../common";
import { t } from "../../i18n";

type Dir = "roisey_to_partner" | "partner_to_roisey";

/** Demo `A.move`: money moved between Roisey and a partner. */
export function MoveDialog({ open, partnerId, onClose }: { open: boolean; partnerId?: string; onClose: () => void }) {
  const { data: partners = [] } = usePartners();
  const toast = useToast();
  const fail = useErrorToast();
  const w = useWrite<object, PartnerDetail>("POST");
  const [partner, setPartner] = useState(partnerId ?? "");
  const [dir, setDir] = useState<Dir>("roisey_to_partner");
  const [amount, setAmount] = useState("");
  const [currency, setCurrency] = useState("EUR");
  const [date, setDate] = useState(todayIso());
  const [note, setNote] = useState("");
  const freshId = w.fresh;
  useEffect(() => {
    if (open) freshId();
  }, [open, freshId]);
  const chosen = partner || partners[0]?.id || "";
  const submit = async () => {
    const a = parseMinor(amount, exponentOf(currency));
    if (a == null) return toast(t("err.amount_invalid"), faCircleExclamation);
    try {
      await w.run("/api/partner-moves", {
        partner_id: chosen,
        direction: dir,
        moved_on: date,
        amount: Number(a),
        currency,
        note: note.trim() || null,
      });
      onClose();
      toast(t("act.payment.created"));
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title={t("partner.move")}
      sub={t("partner.moveLead")}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="pri" disabled={w.pending} onClick={submit}>
            {t("common.save")}
          </Button>
        </>
      }
    >
      <SelectField
        label={t("role.partner")}
        name="p"
        value={chosen}
        onChange={setPartner}
        options={partners.map((p) => ({ value: p.id, label: p.name }))}
      />
      <Choice
        label={t("partner.direction")}
        name="dir"
        value={dir}
        onChange={setDir}
        options={[
          ["roisey_to_partner", t("partner.toPartner")],
          ["partner_to_roisey", t("partner.toRoisey")],
        ]}
      />
      <div className="grid2">
        <MoneyField label={t("money.amount")} value={amount} onChange={setAmount} required />
        <SelectField label={t("money.currency")} name="cur" value={currency} onChange={setCurrency} options={currencyOptions(SELECTABLE)} />
      </div>
      <TextField label={t("common.date")} type="date" value={date} onChange={setDate} max={todayIso()} />
      <TextField label={t("partner.note")} value={note} onChange={setNote} />
    </Dialog>
  );
}
