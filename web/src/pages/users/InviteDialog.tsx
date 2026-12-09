import { useEffect, useState } from "react";
import type { Role } from "../../api/client";
import { useClients, useWrite } from "../../api/money";
import type { User } from "../../api/surfaces";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Choice, SelectField, TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { useErrorToast } from "../common";
import { t } from "../../i18n";

/** Demo `A.invite`. No e-mail goes out: the person signs in with a code sent to this address. */
export function InviteDialog({ open, clientId, onClose }: { open: boolean; clientId?: string; onClose: () => void }) {
  const toast = useToast();
  const fail = useErrorToast();
  const w = useWrite<object, User>("POST");
  const { data: clients = [] } = useClients();
  const active = clients.filter((c) => !c.archived);
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [role, setRole] = useState<Role>("client");
  const [client, setClient] = useState(clientId ?? "");
  const freshId = w.fresh;
  useEffect(() => {
    if (open) freshId();
  }, [open, freshId]);
  const chosen = client || active[0]?.id || "";
  const submit = async () => {
    try {
      await w.run("/api/users", {
        name: name.trim(),
        email: email.trim(),
        role,
        client_id: role === "client" ? chosen : null,
      });
      setName("");
      setEmail("");
      onClose();
      toast(t("user.invited"));
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title={t("user.inviteTitle")}
      onClose={onClose}
      footer={
        <>
          <span className="small muted" style={{ marginRight: "auto" }}>
            {t("user.inviteNote")}
          </span>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="pri" disabled={w.pending || !name.trim() || !email.trim() || (role === "client" && !chosen)} onClick={submit}>
            {t("user.inviteSend")}
          </Button>
        </>
      }
    >
      <div className="grid2">
        <TextField label={t("common.fullName")} value={name} onChange={setName} required maxLength={100} />
        <TextField label={t("login.email")} type="email" value={email} onChange={setEmail} required />
      </div>
      <Choice<Role>
        label={t("user.role")}
        name="r"
        value={role}
        onChange={setRole}
        options={[
          ["admin", t("role.admin")],
          ["partner", t("role.partner")],
          ["client", t("role.client")],
        ]}
      />
      {role === "client" && (
        <SelectField
          label={t("role.client")}
          name="c"
          value={chosen}
          onChange={setClient}
          options={active.map((c) => ({ value: c.id, label: c.name }))}
          hint={t("user.clientOnly")}
        />
      )}
    </Dialog>
  );
}
