import { useState } from "react";
import { faPlus } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useTasks } from "../../api/work";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { Card } from "../common";
import { NewTaskDialog } from "./NewTaskDialog";
import { TaskRows } from "./TaskRows";
import { t } from "../../i18n";

/** Demo client page `gorev` tab: the client's tasks. */
export function ClientTasksTab({ me, clientId }: { me: Me; clientId: string }) {
  const { data: tasks } = useTasks(clientId);
  const [adding, setAdding] = useState(false);
  return (
    <>
      <Card>{tasks && <TaskRows list={tasks} me={me} />}</Card>
      {!me.view_as && (
        <p className="below">
          <Button onClick={() => setAdding(true)}>
            <Icon icon={faPlus} />
            {t("task.add")}
          </Button>
        </p>
      )}
      <NewTaskDialog open={adding} me={me} clientId={clientId} onClose={() => setAdding(false)} />
    </>
  );
}
