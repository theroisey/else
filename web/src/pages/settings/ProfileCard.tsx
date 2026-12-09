import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { api, type Me } from "../../api/client";
import { Button } from "../../ui/Button";
import { TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { t } from "../../i18n";
import { Av, useErrorToast } from "../common";

/** Demo `P.settings` Profil card: the name can change; the e-mail is where login codes go. */
export function ProfileCard({ me }: { me: Me }) {
  const qc = useQueryClient();
  const toast = useToast();
  const fail = useErrorToast();
  const readOnly = !!me.view_as;
  const who = me.view_as ?? me;
  const [name, setName] = useState(who.name);
  const [pending, setPending] = useState(false);
  const save = async () => {
    setPending(true);
    try {
      qc.setQueryData(["me"], await api<Me>("PATCH", "/api/me", { name: name.trim() }));
      toast(t("common.saved"));
    } catch (e) {
      fail(e);
    } finally {
      setPending(false);
    }
  };
  return (
    <section className="card">
      <header className="ch">
        <h2>{t("settings.profile")}</h2>
      </header>
      <div className="cb stackv" style={{ gap: 14 }}>
        <div className="cellu">
          <Av name={who.name} role={who.role} />
          <div>
            <b>{who.name}</b>
            <div className="small muted">{t(`role.${who.role}`)}</div>
          </div>
        </div>
        <TextField label={t("common.fullName")} value={name} onChange={setName} disabled={readOnly} maxLength={100} />
        <TextField
          label={t("login.email")}
          value={readOnly ? "" : me.email}
          onChange={() => {}}
          disabled
          hint={t("settings.emailCodeHint")}
        />
        {!readOnly && (
          <div>
            <Button disabled={pending || !name.trim() || name.trim() === me.name} onClick={save}>
              {t("common.save")}
            </Button>
          </div>
        )}
      </div>
    </section>
  );
}
