import { useQuery } from "@tanstack/react-query";
import { api, ApiError, csrfToken } from "./client";
import { intlLocale, t } from "../i18n";

export type ReqStatus = "new" | "review" | "working" | "info" | "approval" | "done" | "cancelled";
export type ReqType = "bug" | "change" | "new" | "ads" | "question";
export type Priority = "normal" | "urgent";
export type Target = "dev" | "partner";
export type ReqFilter = "open" | "approval" | "done" | "all" | "mine" | "dev" | "partner" | "unassigned";

export type FileMeta = { id: string; name: string; mime: string; size: number };

export type RequestRow = {
  id: string;
  number: number;
  title: string;
  type: ReqType;
  priority: Priority;
  client_id: string;
  client_name: string;
  target: Target;
  partner_id: string | null;
  partner_name: string | null;
  assignee_id: string | null;
  assignee_name: string | null;
  status: ReqStatus;
  last_at: string;
  unread: number;
};
export type RequestList = {
  rows: RequestRow[];
  counts: Record<ReqFilter, number>;
};

/** A system line's event; the UI renders it in the user's language. */
export type SysEvent =
  | { e: "status"; s: ReqStatus }
  | { e: "assigned"; u: string }
  | { e: "unassigned" }
  | { e: "handover"; to: Target; u: string }
  | { e: "approved"; u: string }
  | { e: "auto_approved" }
  | { e: "revision" }
  | { e: "cancelled"; u: string };

export type RequestItem = {
  id: string;
  kind: "message" | "delivery" | "system";
  author_id: string | null;
  author_name: string | null;
  author_role: "admin" | "partner" | "client" | null;
  body: string;
  event: SysEvent | null;
  delivery_result: "approved" | "revision" | null;
  created_at: string;
  files: FileMeta[];
};

export type RequestDetail = {
  id: string;
  number: number;
  client_id: string;
  client_name: string;
  opened_by: string | null;
  opened_by_name: string | null;
  target: Target;
  partner_id: string | null;
  partner_name: string | null;
  assignee_id: string | null;
  assignee_name: string | null;
  title: string;
  type: ReqType;
  priority: Priority;
  status: ReqStatus;
  created_at: string;
  updated_at: string;
  items: RequestItem[];
  can_handle: boolean;
  requester_side: boolean;
  approval_deadline: string | null;
};

export type Notification = {
  id: string;
  kind: "created" | "message" | "delivered" | "approved" | "revision" | "assigned" | "handover";
  request_id: string;
  request_number: number;
  request_title: string;
  read: boolean;
  created_at: string;
};
export type NotificationList = { unread: number; items: Notification[] };

export type ClientFile = FileMeta & {
  request_id: string;
  request_number: number;
  uploaded_by_name: string | null;
  created_at: string;
};

export const useRequests = (filter: ReqFilter) =>
  useQuery({
    queryKey: ["requests", filter],
    queryFn: () => api<RequestList>("GET", `/api/requests?filter=${filter}`),
  });
export const useRequest = (id: string) =>
  useQuery({
    queryKey: ["request", id],
    queryFn: () => api<RequestDetail>("GET", `/api/requests/${id}`),
  });
export const useRequestTargets = (clientId: string) =>
  useQuery({
    queryKey: ["request-targets", clientId],
    queryFn: () => api<{ id: string; name: string }[]>("GET", `/api/request-targets?client_id=${clientId}`),
    enabled: !!clientId,
  });
export const useNotifications = () =>
  useQuery({
    queryKey: ["notifications"],
    queryFn: () => api<NotificationList>("GET", "/api/notifications"),
    refetchInterval: 60_000,
  });
export const useClientFiles = (clientId: string) =>
  useQuery({
    queryKey: ["files", clientId],
    queryFn: () => api<ClientFile[]>("GET", `/api/files?client_id=${clientId}`),
    enabled: !!clientId,
  });

/** At most 25 MB per file (spec §7). */
export const MAX_FILE = 25 * 1024 * 1024;

/** Uploads one file for `clientId`; it stays staged until a request item attaches it. */
export async function uploadFile(file: File, clientId: string): Promise<FileMeta> {
  if (file.size > MAX_FILE) throw new ApiError(413, "file_too_large");
  const form = new FormData();
  form.set("request_id", crypto.randomUUID());
  form.set("client_id", clientId);
  form.set("file", file, file.name);
  const headers: Record<string, string> = {};
  const token = csrfToken();
  if (token) headers["x-csrf"] = token;
  const res = await fetch("/api/files", {
    method: "POST",
    headers,
    credentials: "same-origin",
    body: form,
  });
  const text = await res.text();
  const data = text ? (JSON.parse(text) as unknown) : null;
  if (!res.ok) throw new ApiError(res.status, (data as { error?: string } | null)?.error ?? "internal");
  return data as FileMeta;
}

/** Demo size label: "1,4 MB" or "320 KB", with the active locale's decimal mark and unit. */
export const fileSize = (n: number) =>
  n > 1048576
    ? t("file.mb", { n: new Intl.NumberFormat(intlLocale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(n / 1048576) })
    : t("file.kb", { n: Math.max(1, Math.round(n / 1024)) });

export type UserRow = {
  id: string;
  name: string;
  role: "admin" | "partner" | "client";
  status: string;
};
/** Active admins, for the assignee select (admin only). */
export const useAdmins = (enabled: boolean) =>
  useQuery({
    queryKey: ["users"],
    queryFn: () => api<UserRow[]>("GET", "/api/users"),
    enabled,
    select: (list) => list.filter((u) => u.role === "admin" && u.status === "active"),
  });
