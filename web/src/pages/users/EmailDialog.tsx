import { useEffect, useState } from "react";
import { useWrite } from "../../api/money";
import type { User } from "../../api/surfaces";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { useErrorToast } from "../common";
import { t } from "../../i18n";

/** Replaces the address of an invited user, e.g. an imported partner's placeholder. */
export function EmailDialog({ user, onClose }: { user: User | null; onClose: () => void }) {
  const toast = useToast();
  const fail = useErrorToast();
  const w = useWrite<{ email: string }, User>("PATCH");
  const [email, setEmail] = useState("");
  const freshId = w.fresh;
  useEffect(() => {
    if (user) {
      freshId();
      setEmail(user.email);
    }
  }, [user, freshId]);
  const submit = async () => {
    if (!user) return;
    try {
      await w.run(`/api/users/${user.id}`, { email: email.trim() });
      onClose();
      toast(t("user.emailSaved"));
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={!!user}
      title={t("user.editEmail")}
      onClose={onClose}
      footer={
        <>
          <span className="small muted" style={{ marginRight: "auto" }}>
            {t("user.inviteNote")}
          </span>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="pri" disabled={w.pending || !email.trim()} onClick={submit}>
            {t("common.save")}
          </Button>
        </>
      }
    >
      <TextField label={t("login.email")} type="email" value={email} onChange={setEmail} required />
    </Dialog>
  );
}
