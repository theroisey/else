import { useEffect, useState } from "react";
import { faCircleExclamation } from "@fortawesome/free-solid-svg-icons";
import { useClients, useWrite, type Expense } from "../../api/money";
import { exponentOf, parseMinor, SELECTABLE } from "../../money";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { currencyOptions, MoneyField, SelectField, TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { short, todayIso, useErrorToast } from "../common";

const CATEGORIES = ["Altyapı", "Yazılım", "Ofis", "Prodüksiyon", "Diğer"];

/** Demo `A.newExpense`. */
export function NewExpenseDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { data: clients = [] } = useClients();
  const toast = useToast();
  const fail = useErrorToast();
  const w = useWrite<object, Expense>("POST");
  const [title, setTitle] = useState("");
  const [category, setCategory] = useState(CATEGORIES[0]);
  const [client, setClient] = useState("");
  const [amount, setAmount] = useState("");
  const [currency, setCurrency] = useState("TRY");
  const [date, setDate] = useState(todayIso());
  const [paid, setPaid] = useState(true);
  const freshId = w.fresh;
  useEffect(() => {
    if (open) freshId();
  }, [open, freshId]);
  const submit = async () => {
    const a = parseMinor(amount, exponentOf(currency));
    if (!title.trim()) return toast("Gideri yazın", faCircleExclamation);
    if (a == null) return toast("Tutarı kontrol edin", faCircleExclamation);
    try {
      await w.run("/api/expenses", {
        title: title.trim(),
        category,
        client_id: client || null,
        amount: Number(a),
        currency,
        expense_date: date,
        paid,
      });
      onClose();
      toast("Gider kaydedildi");
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title="Yeni gider"
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Vazgeç</Button>
          <Button variant="pri" disabled={w.pending} onClick={submit}>
            Gideri kaydet
          </Button>
        </>
      }
    >
      <TextField label="Gider" value={title} onChange={setTitle} required placeholder="Örneğin sunucu kirası" />
      <div className="grid2">
        <SelectField label="Kategori" name="k" value={category} onChange={setCategory} options={CATEGORIES.map((c) => ({ value: c, label: c }))} />
        <SelectField
          label="Müşteri"
          name="c"
          value={client}
          onChange={setClient}
          options={[{ value: "", label: "Şirket içi" }, ...clients.map((c) => ({ value: c.id, label: short(c.name) }))]}
        />
        <MoneyField label="Tutar" value={amount} onChange={setAmount} required />
        <SelectField label="Para birimi" name="cur" value={currency} onChange={setCurrency} options={currencyOptions(SELECTABLE)} />
        <TextField label="Tarih" type="date" value={date} onChange={setDate} />
      </div>
      <label className="cellu paid-toggle">
        <input type="checkbox" className="chk" checked={paid} onChange={(e) => setPaid(e.target.checked)} />
        Ödendi
      </label>
    </Dialog>
  );
}
