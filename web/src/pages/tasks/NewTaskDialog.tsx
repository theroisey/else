import { useEffect, useState } from "react";
import type { Me } from "../../api/client";
import { useWrite } from "../../api/money";
import { useTasks, type Task } from "../../api/work";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { todayIso, useErrorToast } from "../common";
import { AssigneeField, ClientField } from "./fields";

/** Demo `A.newTask`. */
export function NewTaskDialog({ open, me, clientId = "", onClose }: { open: boolean; me: Me; clientId?: string; onClose: () => void }) {
  const toast = useToast();
  const fail = useErrorToast();
  const w = useWrite<object, Task>("POST");
  const { data: tasks = [] } = useTasks();
  const [title, setTitle] = useState("");
  const [assignee, setAssignee] = useState(me.id);
  const [due, setDue] = useState(todayIso());
  const [client, setClient] = useState(clientId);
  const [group, setGroup] = useState("İç işler");
  const freshId = w.fresh;
  useEffect(() => {
    if (open) freshId();
  }, [open, freshId]);
  const groups = [...new Set(tasks.map((t) => t.group))];
  const submit = async () => {
    try {
      await w.run("/api/tasks", {
        title: title.trim(),
        assignee_id: assignee,
        due_date: due || null,
        client_id: client || null,
        group: group.trim(),
      });
      setTitle("");
      onClose();
      toast("Görev eklendi");
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title="Yeni görev"
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Vazgeç</Button>
          <Button variant="pri" disabled={w.pending || !title.trim()} onClick={submit}>
            Görevi ekle
          </Button>
        </>
      }
    >
      <TextField label="Görev" value={title} onChange={setTitle} required maxLength={200} />
      <div className="grid2">
        <AssigneeField me={me} value={assignee} onChange={setAssignee} />
        <TextField label="Son tarih" type="date" value={due} onChange={setDue} />
        <ClientField value={client} onChange={setClient} />
        <TextField label="Grup" value={group} onChange={setGroup} list="task-groups" maxLength={80} />
      </div>
      <datalist id="task-groups">
        {groups.map((g) => (
          <option key={g} value={g} />
        ))}
      </datalist>
    </Dialog>
  );
}
