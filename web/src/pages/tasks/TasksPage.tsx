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
import { t, type Key } from "../../i18n";

type Tab = "tasks" | "rem" | "rec";
const TABS: [Tab, Key][] = [
  ["tasks", "nav.tasks"],
  ["rem", "task.reminders"],
  ["rec", "task.recurring"],
];
const ADD: Record<Tab, Key> = { tasks: "task.new", rem: "task.reminder", rec: "task.recurringTask" };

/** Demo `P.tasks`. The tab lives in `?t=` so a reminder push opens Hatırlatıcılar. */
export function TasksPage({ me }: { me: Me }) {
  const [params, setParams] = useSearchParams();
  const tab: Tab = (["tasks", "rem", "rec"] as const).find((x) => x === params.get("t")) ?? "tasks";
  const [adding, setAdding] = useState<Tab | null>(null);
  const role = roleOf(me);
  return (
    <>
      <Head title={t("nav.tasks")} sub={role === "partner" ? t("task.leadPartner") : t("task.leadAdmin")}>
        {!me.view_as && (
          <Button variant="pri" onClick={() => setAdding(tab)}>
            <Icon icon={faPlus} />
            {t(ADD[tab])}
          </Button>
        )}
      </Head>
      <Seg
        items={TABS.map(([id, key]) => [id, t(key)] as [Tab, string])}
        value={tab}
        onChange={(x) => setParams(x === "tasks" ? {} : { t: x }, { replace: true })}
      />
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
  for (const task of tasks) groups.set(task.group, [...(groups.get(task.group) ?? []), task]);
  return (
    <div className="grid2c">
      {[...groups].map(([g, list]) => (
        <Card
          key={g}
          title={
            <>
              {g} <span className="cnt2">{t("task.openCount", { n: list.filter((x) => !x.done).length })}</span>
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
