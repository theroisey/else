import { useState } from "react";
import { faUserPlus } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useUsers } from "../../api/surfaces";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { Card, Head } from "../common";
import { t } from "../../i18n";
import { InviteDialog } from "./InviteDialog";
import { UserTable } from "./UserTable";

const GROUPS = [
  ["admin", "user.admins"],
  ["partner", "user.partners"],
  ["client", "user.clients"],
] as const;

/** Demo `P.users`. */
export function UsersPage({ me }: { me: Me }) {
  const { data: users = [] } = useUsers();
  const [inviting, setInviting] = useState(false);
  const readOnly = !!me.view_as;
  return (
    <>
      <Head title={t("nav.users")} sub={t("user.lead")}>
        {!readOnly && (
          <Button variant="pri" onClick={() => setInviting(true)}>
            <Icon icon={faUserPlus} />
            {t("user.invite")}
          </Button>
        )}
      </Head>
      <div className="stackv">
        {GROUPS.map(([role, label]) => {
          const list = users.filter((u) => u.role === role);
          return (
            <Card
              key={role}
              title={
                <>
                  {t(label)} <span className="cnt2">{list.length}</span>
                </>
              }
            >
              <UserTable list={list} me={me} />
            </Card>
          );
        })}
      </div>
      {!readOnly && <InviteDialog open={inviting} onClose={() => setInviting(false)} />}
    </>
  );
}
