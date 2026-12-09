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
import { weekdayNames } from "./rule";
import { t } from "../../i18n";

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
      toast(t("task.recurringAdded"));
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title={t("task.recurringTask")}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="pri" disabled={w.pending || !valid} onClick={submit}>
            {t("common.add")}
          </Button>
        </>
      }
    >
      <TextField label={t("task.task")} value={title} onChange={setTitle} required maxLength={200} />
      <Choice
        label={t("task.repeat")}
        name="f"
        value={freq}
        onChange={setFreq}
        options={[
          ["daily", t("rule.daily")],
          ["weekly", t("task.weekly")],
          ["monthly", t("task.monthly")],
        ]}
      />
      <div className="grid2">
        <TextField
          label={t("task.interval")}
          type="number"
          min={1}
          max={365}
          value={interval}
          onChange={setEvery}
          hint={t(`task.every.${freq}`)}
        />
        {freq === "weekly" && (
          <SelectField
            label={t("task.weekday")}
            name="w"
            value={weekday}
            onChange={setWeekday}
            options={weekdayNames().map((d, i) => ({ value: String(i + 1), label: d }))}
          />
        )}
        {freq === "monthly" && (
          <TextField label={t("task.monthday")} type="number" min={1} max={31} value={monthday} onChange={setMonthday} />
        )}
        <AssigneeField me={me} value={assignee} onChange={setAssignee} />
        <ClientField value={client} onChange={setClient} />
      </div>
    </Dialog>
  );
}
