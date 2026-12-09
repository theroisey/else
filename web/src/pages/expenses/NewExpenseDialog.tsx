import { useEffect, useState } from "react";
import { faCircleExclamation } from "@fortawesome/free-solid-svg-icons";
import { useClients, useWrite, type Expense } from "../../api/money";
import { exponentOf, parseMinor, SELECTABLE } from "../../money";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { currencyOptions, MoneyField, SelectField, TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { t, type Key } from "../../i18n";
import { short, todayIso, useErrorToast } from "../common";

/** Stored category values (data, kept as written) and their dictionary keys. */
export const CATEGORIES: [string, Key][] = [
  ["Altyapı", "expense.cat.infra"], // i18n-data
  ["Yazılım", "expense.cat.software"], // i18n-data
  ["Ofis", "expense.cat.office"], // i18n-data
  ["Prodüksiyon", "expense.cat.production"], // i18n-data
  ["Diğer", "expense.cat.other"], // i18n-data
];
/** The category in the active locale; one not in the list is shown as stored. */
export const categoryLabel = (c: string) => {
  const k = CATEGORIES.find(([v]) => v === c)?.[1];
  return k ? t(k) : c;
};

/** Demo `A.newExpense`. */
export function NewExpenseDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { data: clients = [] } = useClients();
  const toast = useToast();
  const fail = useErrorToast();
  const w = useWrite<object, Expense>("POST");
  const [title, setTitle] = useState("");
  const [category, setCategory] = useState(CATEGORIES[0][0]);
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
    if (!title.trim()) return toast(t("expense.titleRequired"), faCircleExclamation);
    if (a == null) return toast(t("err.amount_invalid"), faCircleExclamation);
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
      toast(t("expense.saved"));
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title={t("expense.new")}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="pri" disabled={w.pending} onClick={submit}>
            {t("expense.save")}
          </Button>
        </>
      }
    >
      <TextField label={t("expense.expense")} value={title} onChange={setTitle} required placeholder={t("expense.placeholder")} />
      <div className="grid2">
        <SelectField
          label={t("expense.category")}
          name="k"
          value={category}
          onChange={setCategory}
          options={CATEGORIES.map(([value, key]) => ({ value, label: t(key) }))}
        />
        <SelectField
          label={t("role.client")}
          name="c"
          value={client}
          onChange={setClient}
          options={[{ value: "", label: t("expense.internal") }, ...clients.map((c) => ({ value: c.id, label: short(c.name) }))]}
        />
        <MoneyField label={t("money.amount")} value={amount} onChange={setAmount} required />
        <SelectField label={t("money.currency")} name="cur" value={currency} onChange={setCurrency} options={currencyOptions(SELECTABLE)} />
        <TextField label={t("common.date")} type="date" value={date} onChange={setDate} />
      </div>
      <label className="cellu paid-toggle">
        <input type="checkbox" className="chk" checked={paid} onChange={(e) => setPaid(e.target.checked)} />
        {t("charge.paid")}
      </label>
    </Dialog>
  );
}
