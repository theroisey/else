import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { api, type Role } from "./client";

export type UserStatus = "active" | "invited" | "disabled";
export type User = {
  id: string;
  name: string;
  email: string;
  role: Role;
  client_id: string | null;
  client_name: string | null;
  status: UserStatus;
  created_at: string;
};

/** Every user (admin only); the Users page and a client's Kullanıcılar tab filter it. */
export const useUsers = () => useQuery({ queryKey: ["users"], queryFn: () => api<User[]>("GET", "/api/users") });

export type AuditRow = {
  id: number;
  at: string;
  actor_id: string | null;
  actor_name: string | null;
  view_as_name: string | null;
  action: string;
  entity: string;
  entity_id: string | null;
  subject: string | null;
  client_id: string | null;
  client_name: string | null;
};
type AuditPage = { items: AuditRow[]; next: number | null };

/** The audit log, newest first, 100 rows a page (admin only). */
export const useAudit = (clientId?: string) =>
  useInfiniteQuery({
    queryKey: ["audit", clientId ?? ""],
    initialPageParam: 0,
    queryFn: ({ pageParam }) => {
      const q = new URLSearchParams();
      if (clientId) q.set("client_id", clientId);
      if (pageParam) q.set("before", String(pageParam));
      const s = q.toString();
      return api<AuditPage>("GET", `/api/audit${s ? `?${s}` : ""}`);
    },
    getNextPageParam: (last) => last.next ?? undefined,
  });
