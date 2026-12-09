import { useQuery } from "@tanstack/react-query";

export class ApiError extends Error {
  constructor(
    public status: number,
    public code: string,
  ) {
    super(`${status} ${code}`);
  }
}

// The server's date in APP_TIMEZONE, from /api/me; date defaults and limits follow it.
let today: string | null = null;
export const serverToday = () => today;

// CSRF token lives in memory only; it is never written to storage.
let csrf: string | null = null;
export function setCsrf(value: string | null) {
  csrf = value;
}
export const csrfToken = () => csrf;

export async function api<T>(method: string, path: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = {};
  if (body !== undefined) headers["content-type"] = "application/json";
  if (method !== "GET" && csrf) headers["x-csrf"] = csrf;
  const res = await fetch(path, {
    method,
    headers,
    credentials: "same-origin",
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await res.text();
  const data = text ? (JSON.parse(text) as unknown) : null;
  if (!res.ok) {
    const code = (data as { error?: string } | null)?.error ?? "internal";
    throw new ApiError(res.status, code);
  }
  return data as T;
}

export type Role = "admin" | "partner" | "client";
export type Locale = "tr" | "en" | "ro" | "de" | "fr";
export type Theme = "system" | "light" | "dark";
export type Me = {
  id: string;
  name: string;
  email: string;
  role: Role;
  client_id: string | null;
  client_name: string | null;
  locale: Locale;
  theme: Theme;
  csrf: string;
  view_as: null | { id: string; name: string; role: Role; client_id: string | null; client_name: string | null };
  /** Today in APP_TIMEZONE (YYYY-MM-DD). */
  today?: string;
  /** APP_TIMEZONE, e.g. "Europe/Istanbul": reminder times are shown in it. */
  timezone?: string;
};

export async function fetchMe(): Promise<Me | null> {
  try {
    const me = await api<Me>("GET", "/api/me");
    setCsrf(me.csrf);
    today = me.today ?? null;
    return me;
  } catch (e) {
    if (e instanceof ApiError && e.status === 401) {
      setCsrf(null);
      return null;
    }
    throw e;
  }
}

/** The signed-in user, or `null` when signed out. */
export function useMe() {
  return useQuery({ queryKey: ["me"], queryFn: fetchMe, staleTime: 60_000, retry: false });
}
