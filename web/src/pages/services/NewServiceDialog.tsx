import { useEffect, useState } from "react";
import { faCircleExclamation } from "@fortawesome/free-solid-svg-icons";
import { useClients, usePartners, useWrite, type Service } from "../../api/money";
import { exponentOf, parseMinor, SELECTABLE } from "../../money";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Choice, currencyOptions, MoneyField, SelectField, TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { addMonths, monthStart, todayIso, useErrorToast } from "../common";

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
    const sh = share.trim() ? parseMinor(share, exp) : 0n;
    if (!name.trim()) return toast("Hizmet adını yazın", faCircleExclamation);
    if (a == null) return toast("Tutarı kontrol edin", faCircleExclamation);
    if (sh == null || sh > a) return toast("Ortağın payı hizmet tutarını aşamaz", faCircleExclamation);
    if (partner && sh === 0n) return toast("Ortağın payını yazın", faCircleExclamation);
    if (!partner && sh > 0n) return toast("Pay için bir ortak seçin", faCircleExclamation);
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
      toast("Hizmet oluşturuldu");
    } catch (e) {
      fail(e);
    }
  };

  return (
    <Dialog
      open={open}
      title="Yeni hizmet"
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Vazgeç</Button>
          <Button variant="pri" disabled={w.pending} onClick={submit}>
            Hizmeti oluştur
          </Button>
        </>
      }
    >
      <SelectField label="Müşteri" name="c" value={chosenClient} onChange={setClient} options={active.map((c) => ({ value: c.id, label: c.name }))} />
      <TextField label="Hizmet adı" value={name} onChange={setName} required placeholder="Örneğin reklam danışmanlığı" />
      <Choice label="Sıklık" name="f" value={freq} onChange={setFreq} options={[["monthly", "Aylık"], ["once", "Tek seferlik"]]} />
      <div className="grid2">
        <MoneyField label="Tutar" value={amount} onChange={setAmount} required />
        <SelectField label="Para birimi" name="cur" value={currency} onChange={setCurrency} options={currencyOptions(SELECTABLE)} />
      </div>
      <TextField
        label="Başlangıç"
        type="date"
        value={start}
        onChange={setStart}
        required
        hint={freq === "monthly" ? "Aylık hizmetlerde borç her ayın 1’inde oluşur." : undefined}
      />
      <div className="grid2">
        <SelectField
          label="Ortak"
          name="p"
          value={partner}
          onChange={setPartner}
          options={[{ value: "", label: "Yok" }, ...partners.filter((p) => p.status !== "disabled").map((p) => ({ value: p.id, label: p.name }))]}
        />
        <MoneyField label="Ortağın payı" value={share} onChange={setShare} hint="Hizmet tutarının içinden." />
      </div>
    </Dialog>
  );
}
