import { useState } from "react";
import { faUserPlus } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useUsers } from "../../api/surfaces";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { Card, Head } from "../common";
import { InviteDialog } from "./InviteDialog";
import { UserTable } from "./UserTable";

const GROUPS = [
  ["admin", "Yöneticiler"],
  ["partner", "Ortaklar"],
  ["client", "Müşteri kullanıcıları"],
] as const;

/** Demo `P.users`. */
export function UsersPage({ me }: { me: Me }) {
  const { data: users = [] } = useUsers();
  const [inviting, setInviting] = useState(false);
  const readOnly = !!me.view_as;
  return (
    <>
      <Head title="Kullanıcılar" sub="Üç rol: yönetici her şeyi görür, ortak kendi hizmetlerini, müşteri kendi hesabını.">
        {!readOnly && (
          <Button variant="pri" onClick={() => setInviting(true)}>
            <Icon icon={faUserPlus} />
            Davet et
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
                  {label} <span className="cnt2">{list.length}</span>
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
