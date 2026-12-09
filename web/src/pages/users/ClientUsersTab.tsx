import { useState } from "react";
import { faUserPlus } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useUsers } from "../../api/surfaces";
import { Icon } from "../../ui/Icon";
import { Card } from "../common";
import { t } from "../../i18n";
import { InviteDialog } from "./InviteDialog";
import { UserTable } from "./UserTable";

/** Demo client tab `kisi`: who can sign in for this client (admin only). */
export function ClientUsersTab({ me, clientId }: { me: Me; clientId: string }) {
  const { data: users = [] } = useUsers();
  const [inviting, setInviting] = useState(false);
  const readOnly = !!me.view_as;
  return (
    <>
      <Card
        title={t("user.canSignIn")}
        link={
          !readOnly && (
            <button type="button" className="lnk" onClick={() => setInviting(true)}>
              <Icon icon={faUserPlus} />
              {t("user.invite")}
            </button>
          )
        }
      >
        <UserTable list={users.filter((u) => u.client_id === clientId)} me={me} />
      </Card>
      {!readOnly && <InviteDialog open={inviting} clientId={clientId} onClose={() => setInviting(false)} />}
    </>
  );
}
