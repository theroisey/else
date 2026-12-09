import { useState } from "react";
import { useSearchParams } from "react-router";
import { faPlus } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useRecurring, useReminders, useTasks, type Task } from "../../api/work";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { Seg } from "../../ui/Seg";
import { Card, Head, roleOf } from "../common";
import { NewRecurringDialog } from "./NewRecurringDialog";
import { NewReminderDialog } from "./NewReminderDialog";
import { NewTaskDialog } from "./NewTaskDialog";
import { RecurringTable } from "./RecurringTable";
import { ReminderRows } from "./ReminderRows";
import { TaskRows } from "./TaskRows";

type Tab = "tasks" | "rem" | "rec";
const TABS: [Tab, string][] = [
  ["tasks", "Görevler"],
  ["rem", "Hatırlatıcılar"],
  ["rec", "Tekrarlayan"],
];
const ADD: Record<Tab, string> = { tasks: "Yeni görev", rem: "Hatırlatıcı", rec: "Tekrarlayan görev" };

/** Demo `P.tasks`. The tab lives in `?t=` so a reminder push opens Hatırlatıcılar. */
export function TasksPage({ me }: { me: Me }) {
  const [params, setParams] = useSearchParams();
  const tab: Tab = (["tasks", "rem", "rec"] as const).find((x) => x === params.get("t")) ?? "tasks";
  const [adding, setAdding] = useState<Tab | null>(null);
  const role = roleOf(me);
  return (
    <>
      <Head
        title="Görevler"
        sub={role === "partner" ? "Size atanan ve müşterilerinizle ilgili görevler." : "Tüm görevler, proje gruplarına göre."}
      >
        {!me.view_as && (
          <Button variant="pri" onClick={() => setAdding(tab)}>
            <Icon icon={faPlus} />
            {ADD[tab]}
          </Button>
        )}
      </Head>
      <Seg items={TABS} value={tab} onChange={(t) => setParams(t === "tasks" ? {} : { t }, { replace: true })} />
      {tab === "tasks" && <TaskGroups me={me} />}
      {tab === "rem" && <Reminders me={me} />}
      {tab === "rec" && <RecurringList me={me} />}
      <NewTaskDialog open={adding === "tasks"} me={me} onClose={() => setAdding(null)} />
      <NewReminderDialog open={adding === "rem"} onClose={() => setAdding(null)} />
      <NewRecurringDialog open={adding === "rec"} me={me} onClose={() => setAdding(null)} />
    </>
  );
}

/** Tasks grouped by `group`, each card showing its open count. */
function TaskGroups({ me }: { me: Me }) {
  const { data: tasks } = useTasks();
  if (!tasks) return null;
  if (!tasks.length)
    return (
      <Card>
        <TaskRows list={[]} me={me} />
      </Card>
    );
  const groups = new Map<string, Task[]>();
  for (const t of tasks) groups.set(t.group, [...(groups.get(t.group) ?? []), t]);
  return (
    <div className="grid2c">
      {[...groups].map(([g, list]) => (
        <Card
          key={g}
          title={
            <>
              {g} <span className="cnt2">{list.filter((t) => !t.done).length} açık</span>
            </>
          }
        >
          <TaskRows list={list} me={me} />
        </Card>
      ))}
    </div>
  );
}

function Reminders({ me }: { me: Me }) {
  const { data } = useReminders();
  return <Card>{data && <ReminderRows list={data} me={me} />}</Card>;
}

function RecurringList({ me }: { me: Me }) {
  const { data } = useRecurring();
  return <Card>{data && <RecurringTable list={data} me={me} />}</Card>;
}
