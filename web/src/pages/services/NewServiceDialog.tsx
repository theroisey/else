import { useEffect, useState } from "react";
import { faCircleExclamation } from "@fortawesome/free-solid-svg-icons";
import { useClients, usePartners, useWrite, type Service } from "../../api/money";
import { exponentOf, parseMinor, parseShare, SELECTABLE } from "../../money";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Choice, currencyOptions, MoneyField, SelectField, TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { addMonths, monthStart, todayIso, useErrorToast } from "../common";
import { t } from "../../i18n";

/** Demo `A.newService`. */
export function NewServiceDialog({ open, onClose, clientId }: { open: boolean; onClose: () => void; clientId?: string }) {
  const { data: clients = [] } = useClients();
  const { data: partners = [] } = usePartners();
  const toast = useToast();
  const fail = useErrorToast();
  const w = useWrite<object, Service>("POST");
  const [client, setClient] = useState(clientId ?? "");
  const [name, setName] = useState("");
  const [freq, setFreq] = useState<"monthly" | "once">("monthly");
  const [amount, setAmount] = useState("");
  const [currency, setCurrency] = useState("EUR");
  const [start, setStart] = useState(addMonths(todayIso(), 1));
  const [partner, setPartner] = useState("");
  const [share, setShare] = useState("");
  const freshId = w.fresh;
  useEffect(() => {
    if (open) freshId();
  }, [open, freshId]);
  const active = clients.filter((c) => !c.archived);
  const chosenClient = client || active[0]?.id || "";

  const submit = async () => {
    const exp = exponentOf(currency);
    const a = parseMinor(amount, exp);
    const sh = parseShare(share, exp);
    if (!name.trim()) return toast(t("service.nameRequired"), faCircleExclamation);
    if (a == null) return toast(t("err.amount_invalid"), faCircleExclamation);
    if (sh == null || sh > a) return toast(t("err.share_exceeds_amount"), faCircleExclamation);
    if (partner && sh === 0n) return toast(t("service.shareRequired"), faCircleExclamation);
    if (!partner && sh > 0n) return toast(t("err.partner_required_for_share"), faCircleExclamation);
    const startDate = freq === "monthly" ? monthStart(start) : start;
    try {
      await w.run("/api/services", {
        client_id: chosenClient,
        name: name.trim(),
        frequency: freq,
        start_date: startDate,
        amount: Number(a),
        currency,
        partner_id: partner || null,
        partner_share: Number(sh),
      });
      onClose();
      toast(t("service.created"));
    } catch (e) {
      fail(e);
    }
  };

  return (
    <Dialog
      open={open}
      title={t("service.new")}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="pri" disabled={w.pending} onClick={submit}>
            {t("service.create")}
          </Button>
        </>
      }
    >
      <SelectField
        label={t("role.client")}
        name="c"
        value={chosenClient}
        onChange={setClient}
        options={active.map((c) => ({ value: c.id, label: c.name }))}
      />
      <TextField label={t("service.name")} value={name} onChange={setName} required placeholder={t("service.namePlaceholder")} />
      <Choice
        label={t("service.frequency")}
        name="f"
        value={freq}
        onChange={setFreq}
        options={[
          ["monthly", t("service.monthly")],
          ["once", t("service.once")],
        ]}
      />
      <div className="grid2">
        <MoneyField label={t("money.amount")} value={amount} onChange={setAmount} required />
        <SelectField label={t("money.currency")} name="cur" value={currency} onChange={setCurrency} options={currencyOptions(SELECTABLE)} />
      </div>
      <TextField
        label={t("service.start")}
        type="date"
        value={start}
        onChange={setStart}
        required
        hint={freq === "monthly" ? t("service.startHint") : undefined}
      />
      <div className="grid2">
        <SelectField
          label={t("role.partner")}
          name="p"
          value={partner}
          onChange={setPartner}
          options={[
            { value: "", label: t("common.none") },
            ...partners.filter((p) => p.status !== "disabled").map((p) => ({ value: p.id, label: p.name })),
          ]}
        />
        <MoneyField label={t("service.share")} value={share} onChange={setShare} hint={t("service.shareHint")} />
      </div>
    </Dialog>
  );
}
