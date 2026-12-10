import { useState } from "react";
import { useNavigate } from "react-router";
import { useQueryClient } from "@tanstack/react-query";
import { faEye } from "@fortawesome/free-solid-svg-icons";
import { api, type Me } from "../../api/client";
import { useWrite } from "../../api/money";
import type { User } from "../../api/surfaces";
import { Badge } from "../../ui/Badge";
import { Button } from "../../ui/Button";
import { Empty } from "../../ui/Empty";
import { Icon } from "../../ui/Icon";
import { Av, roleOf, short, useErrorToast } from "../common";
import { EmailDialog } from "./EmailDialog";
import { t } from "../../i18n";

function StatusBadge({ status }: { status: User["status"] }) {
  if (status === "active") return <Badge tone="ok">{t("user.active")}</Badge>;
  if (status === "invited") return <Badge tone="wa">{t("user.invited")}</Badge>;
  return <Badge>{t("user.disabled")}</Badge>;
}

/** Demo `userTable`: person, role, client and status; admins get view-as and enable/disable. */
export function UserTable({ list, me }: { list: User[]; me: Me }) {
  const nav = useNavigate();
  const qc = useQueryClient();
  const fail = useErrorToast();
  const w = useWrite<{ status: string }, User>("PATCH");
  const adm = roleOf(me) === "admin" && !me.view_as;
  const [editing, setEditing] = useState<User | null>(null);
  if (!list.length) return <Empty>{t("user.none")}</Empty>;
  const viewAs = async (u: User) => {
    try {
      await api("POST", "/api/view-as", { user_id: u.id });
      await qc.invalidateQueries();
      nav("/");
    } catch (e) {
      fail(e);
    }
  };
  const toggle = (u: User) => {
    w.run(`/api/users/${u.id}`, { status: u.status === "disabled" ? "active" : "disabled" }).catch(fail);
  };
  return (
    <div className="tw">
      {editing && <EmailDialog user={editing} onClose={() => setEditing(null)} />}
      <table className="stack">
        <thead>
          <tr>
            <th>{t("user.person")}</th>
            <th>{t("user.role")}</th>
            <th>{t("role.client")}</th>
            <th>{t("common.status")}</th>
            {adm && <th />}
          </tr>
        </thead>
        <tbody>
          {list.map((u) => (
            <tr key={u.id}>
              <td data-l={t("user.person")}>
                <span className="cellu">
                  <Av name={u.name} role={u.role} />
                  <span>
                    <b>{u.name}</b>
                    <div className="sub">{u.email}</div>
                  </span>
                </span>
              </td>
              <td data-l={t("user.role")}>{t(`role.${u.role}`)}</td>
              <td data-l={t("role.client")}>{u.client_name ? short(u.client_name) : <span className="muted">—</span>}</td>
              <td data-l={t("common.status")}>
                <StatusBadge status={u.status} />
              </td>
              {adm && (
                <td className="num">
                  {u.status === "invited" && (
                    <Button size="sm" variant="ghost" onClick={() => setEditing(u)}>
                      {t("user.editEmail")}
                    </Button>
                  )}{" "}
                  {u.role !== "admin" && u.status !== "disabled" && (
                    <Button size="sm" onClick={() => viewAs(u)}>
                      <Icon icon={faEye} />
                      {t("user.viewAs")}
                    </Button>
                  )}{" "}
                  {u.id !== me.id && (
                    <Button size="sm" variant="ghost" disabled={w.pending} onClick={() => toggle(u)}>
                      {u.status === "disabled" ? t("user.enable") : t("user.disable")}
                    </Button>
                  )}
                </td>
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
