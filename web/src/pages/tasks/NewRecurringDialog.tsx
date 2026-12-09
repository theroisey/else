import { useEffect, useState } from "react";
import type { Me } from "../../api/client";
import { useWrite } from "../../api/money";
import type { Freq, Recurring } from "../../api/work";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Choice, SelectField, TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { useErrorToast } from "../common";
import { AssigneeField, ClientField } from "./fields";
import { WEEKDAYS } from "./rule";

const int = (s: string) => (/^\d+$/.test(s) ? Number(s) : NaN);

/**
 * Demo `A.newRec`. The demo's three presets become the full rule of spec §8: every N days,
 * weeks on a weekday, or months on a day of the month.
 */
export function NewRecurringDialog({ open, me, onClose }: { open: boolean; me: Me; onClose: () => void }) {
  const toast = useToast();
  const fail = useErrorToast();
  const w = useWrite<object, Recurring>("POST");
  const [title, setTitle] = useState("");
  const [freq, setFreq] = useState<Freq>("weekly");
  const [interval, setEvery] = useState("1");
  const [weekday, setWeekday] = useState("1");
  const [monthday, setMonthday] = useState("1");
  const [assignee, setAssignee] = useState(me.id);
  const [client, setClient] = useState("");
  const freshId = w.fresh;
  useEffect(() => {
    if (open) freshId();
  }, [open, freshId]);
  const n = int(interval);
  const md = int(monthday);
  const valid = title.trim() && n >= 1 && n <= 365 && (freq !== "monthly" || (md >= 1 && md <= 31));
  const submit = async () => {
    try {
      await w.run("/api/recurring", {
        title: title.trim(),
        assignee_id: assignee,
        client_id: client || null,
        freq,
        interval: n,
        weekday: freq === "weekly" ? Number(weekday) : null,
        monthday: freq === "monthly" ? md : null,
      });
      setTitle("");
      onClose();
      toast("Tekrarlayan görev eklendi");
    } catch (e) {
      fail(e);
    }
  };
  const unit = { daily: "gün", weekly: "hafta", monthly: "ay" }[freq];
  return (
    <Dialog
      open={open}
      title="Tekrarlayan görev"
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Vazgeç</Button>
          <Button variant="pri" disabled={w.pending || !valid} onClick={submit}>
            Ekle
          </Button>
        </>
      }
    >
      <TextField label="Görev" value={title} onChange={setTitle} required maxLength={200} />
      <Choice
        label="Tekrar"
        name="f"
        value={freq}
        onChange={setFreq}
        options={[
          ["daily", "Her gün"],
          ["weekly", "Her hafta"],
          ["monthly", "Her ay"],
        ]}
      />
      <div className="grid2">
        <TextField label="Aralık" type="number" min={1} max={365} value={interval} onChange={setEvery} hint={`Kaç ${unit}da bir`} />
        {freq === "weekly" && (
          <SelectField
            label="Gün"
            name="w"
            value={weekday}
            onChange={setWeekday}
            options={WEEKDAYS.map((d, i) => ({ value: String(i + 1), label: d[0].toLocaleUpperCase("tr") + d.slice(1) }))}
          />
        )}
        {freq === "monthly" && <TextField label="Ayın günü" type="number" min={1} max={31} value={monthday} onChange={setMonthday} />}
        <AssigneeField me={me} value={assignee} onChange={setAssignee} />
        <ClientField value={client} onChange={setClient} />
      </div>
    </Dialog>
  );
}
