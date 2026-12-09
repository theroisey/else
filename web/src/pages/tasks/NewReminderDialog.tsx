import { useEffect, useState } from "react";
import { faBell } from "@fortawesome/free-solid-svg-icons";
import { useWrite } from "../../api/money";
import type { Reminder } from "../../api/work";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { todayIso, useErrorToast } from "../common";
import { addDays, ClientField } from "./fields";
import { t } from "../../i18n";

/** Demo `A.newRem`. The time is local to the office's timezone; the server stores UTC. */
export function NewReminderDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const toast = useToast();
  const fail = useErrorToast();
  const w = useWrite<object, Reminder>("POST");
  const [text, setText] = useState("");
  const [date, setDate] = useState(addDays(todayIso(), 1));
  const [time, setTime] = useState("10:00");
  const [client, setClient] = useState("");
  const freshId = w.fresh;
  useEffect(() => {
    if (open) freshId();
  }, [open, freshId]);
  const submit = async () => {
    try {
      await w.run("/api/reminders", { text: text.trim(), at: `${date}T${time}`, client_id: client || null });
      setText("");
      onClose();
      toast(t("task.reminderAdded"), faBell);
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title={t("task.newReminder")}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="pri" disabled={w.pending || !text.trim() || !date || !time} onClick={submit}>
            {t("common.add")}
          </Button>
        </>
      }
    >
      <TextField label={t("task.reminderWhat")} value={text} onChange={setText} required maxLength={200} />
      <div className="grid2">
        <TextField label={t("common.date")} type="date" value={date} onChange={setDate} />
        <TextField label={t("task.time")} type="time" value={time} onChange={setTime} />
      </div>
      <ClientField value={client} onChange={setClient} />
    </Dialog>
  );
}
