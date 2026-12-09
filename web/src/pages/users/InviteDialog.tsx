import { useEffect, useState } from "react";
import type { Role } from "../../api/client";
import { useClients, useWrite } from "../../api/money";
import type { User } from "../../api/surfaces";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Choice, SelectField, TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { useErrorToast } from "../common";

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
      toast("Davet edildi");
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title="Kullanıcı davet et"
      onClose={onClose}
      footer={
        <>
          <span className="small muted" style={{ marginRight: "auto" }}>
            Kişi bu adrese gelen kodla giriş yapar.
          </span>
          <Button onClick={onClose}>Vazgeç</Button>
          <Button variant="pri" disabled={w.pending || !name.trim() || !email.trim() || (role === "client" && !chosen)} onClick={submit}>
            Davet gönder
          </Button>
        </>
      }
    >
      <div className="grid2">
        <TextField label="Ad soyad" value={name} onChange={setName} required maxLength={100} />
        <TextField label="E-posta" type="email" value={email} onChange={setEmail} required />
      </div>
      <Choice<Role>
        label="Rol"
        name="r"
        value={role}
        onChange={setRole}
        options={[
          ["admin", "Yönetici"],
          ["partner", "Ortak"],
          ["client", "Müşteri"],
        ]}
      />
      {role === "client" && (
        <SelectField
          label="Müşteri"
          name="c"
          value={chosen}
          onChange={setClient}
          options={active.map((c) => ({ value: c.id, label: c.name }))}
          hint="Yalnızca müşteri rolü için."
        />
      )}
    </Dialog>
  );
}
