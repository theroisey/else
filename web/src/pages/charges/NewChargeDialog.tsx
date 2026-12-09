import { useEffect, useState } from "react";
import { faCircleExclamation } from "@fortawesome/free-solid-svg-icons";
import { useClients, useWrite, type Charge } from "../../api/money";
import { exponentOf, parseMinor, SELECTABLE } from "../../money";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { currencyOptions, MoneyField, SelectField, TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { todayIso, useErrorToast } from "../common";
import { t } from "../../i18n";

/** Demo `A.newCharge`: a one-time charge not tied to a service. */
export function NewChargeDialog({ open, onClose, clientId }: { open: boolean; onClose: () => void; clientId?: string }) {
  const { data: clients = [] } = useClients();
  const toast = useToast();
  const fail = useErrorToast();
  const w = useWrite<object, Charge>("POST");
  const [client, setClient] = useState(clientId ?? "");
  const [text, setText] = useState("");
  const [amount, setAmount] = useState("");
  const [currency, setCurrency] = useState("EUR");
  const [due, setDue] = useState(todayIso());
  const freshId = w.fresh;
  useEffect(() => {
    if (open) freshId();
  }, [open, freshId]);
  const active = clients.filter((c) => !c.archived);
  const chosen = client || active[0]?.id || "";
  const submit = async () => {
    const a = parseMinor(amount, exponentOf(currency));
    if (!text.trim()) return toast(t("err.description_required"), faCircleExclamation);
    if (a == null) return toast(t("err.amount_invalid"), faCircleExclamation);
    try {
      await w.run("/api/charges", { client_id: chosen, description: text.trim(), amount: Number(a), currency, due_date: due });
      onClose();
      toast(t("charge.added"));
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title={t("charge.addManual")}
      sub={t("charge.manualLead")}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="pri" disabled={w.pending} onClick={submit}>
            {t("charge.addButton")}
          </Button>
        </>
      }
    >
      <SelectField
        label={t("role.client")}
        name="c"
        value={chosen}
        onChange={setClient}
        options={active.map((c) => ({ value: c.id, label: c.name }))}
      />
      <TextField label={t("common.description")} value={text} onChange={setText} required placeholder={t("charge.descPlaceholder")} />
      <div className="grid2">
        <MoneyField label={t("money.amount")} value={amount} onChange={setAmount} required />
        <SelectField label={t("money.currency")} name="cur" value={currency} onChange={setCurrency} options={currencyOptions(SELECTABLE)} />
      </div>
      <TextField label={t("charge.due")} type="date" value={due} onChange={setDue} />
    </Dialog>
  );
}
