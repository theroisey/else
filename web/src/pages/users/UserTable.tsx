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

const ROLE = { admin: "Yönetici", partner: "Ortak", client: "Müşteri" } as const;

function StatusBadge({ status }: { status: User["status"] }) {
  if (status === "active") return <Badge tone="ok">Aktif</Badge>;
  if (status === "invited") return <Badge tone="wa">Davet edildi</Badge>;
  return <Badge>Kapalı</Badge>;
}

/** Demo `userTable`: person, role, client and status; admins get view-as and enable/disable. */
export function UserTable({ list, me }: { list: User[]; me: Me }) {
  const nav = useNavigate();
  const qc = useQueryClient();
  const fail = useErrorToast();
  const w = useWrite<{ status: string }, User>("PATCH");
  const adm = roleOf(me) === "admin" && !me.view_as;
  if (!list.length) return <Empty>Kullanıcı bulunmuyor.</Empty>;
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
      <table className="stack">
        <thead>
          <tr>
            <th>Kişi</th>
            <th>Rol</th>
            <th>Müşteri</th>
            <th>Durum</th>
            {adm && <th />}
          </tr>
        </thead>
        <tbody>
          {list.map((u) => (
            <tr key={u.id}>
              <td data-l="Kişi">
                <span className="cellu">
                  <Av name={u.name} role={u.role} />
                  <span>
                    <b>{u.name}</b>
                    <div className="sub">{u.email}</div>
                  </span>
                </span>
              </td>
              <td data-l="Rol">{ROLE[u.role]}</td>
              <td data-l="Müşteri">{u.client_name ? short(u.client_name) : <span className="muted">—</span>}</td>
              <td data-l="Durum">
                <StatusBadge status={u.status} />
              </td>
              {adm && (
                <td className="num">
                  {u.role !== "admin" && u.status !== "disabled" && (
                    <Button size="sm" onClick={() => viewAs(u)}>
                      <Icon icon={faEye} />
                      Gözünden gör
                    </Button>
                  )}{" "}
                  {u.id !== me.id && (
                    <Button size="sm" variant="ghost" disabled={w.pending} onClick={() => toggle(u)}>
                      {u.status === "disabled" ? "Aç" : "Kapat"}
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
