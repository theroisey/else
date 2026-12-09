import { useCallback, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { api } from "./client";
import type { Total } from "../money";

export type Currency = { code: string; exponent: number; selectable: boolean };

export type Client = {
  id: string;
  name: string;
  archived: boolean;
  open: Total[];
  overdue: Total[];
  open_requests: number;
};

export type Term = {
  effective_from: string;
  amount: number;
  currency: string;
  partner_id?: string | null;
  partner_name?: string | null;
  partner_share?: number;
};

export type ServiceStatus = "active" | "paused" | "ended";
export type Service = {
  id: string;
  client_id: string;
  client_name: string;
  name: string;
  frequency: "once" | "monthly";
  start_date: string;
  end_date: string | null;
  status: ServiceStatus;
  current: Term;
  next_charge_date: string | null;
  terms?: Term[];
};

export type ChargeStatus = "cancelled" | "paid" | "overdue" | "partial" | "pending";
export type Entry = {
  kind: "payment" | "refund";
  id: string;
  payment_id: string | null;
  date: string;
  amount: number;
  reason?: string;
};
export type Charge = {
  id: string;
  client_id: string;
  client_name: string;
  service_id: string | null;
  period: string | null;
  description: string;
  due_date: string;
  amount: number;
  currency: string;
  net_paid: number;
  remaining: number;
  status: ChargeStatus;
  partner_id?: string | null;
  partner_name?: string | null;
  partner_share?: number;
  entries?: Entry[];
};
export type ChargeList = { rows: Charge[]; remaining: Total[] };
export type ChargeFilter = { status?: string; currency?: string; client_id?: string };

export type HistoryEntry = {
  kind: "payment" | "refund";
  date: string;
  amount: number;
  currency: string;
  description: string;
  charge_id: string;
};

export type Balance = { currency: string; earning: number; paid_out: number; paid_in: number; balance: number };
export type LedgerLine = {
  date: string;
  kind: "payment" | "refund" | "to_partner" | "to_roisey";
  currency: string;
  earning: number;
  moved: number;
  client_name: string;
  description: string;
  amount: number;
};
export type PartnerRow = {
  id: string;
  name: string;
  email: string;
  status: string;
  clients: string[];
  balances: Balance[];
};
export type PartnerDetail = {
  id: string;
  name: string;
  email: string;
  balances: Balance[];
  services: {
    client_name: string;
    name: string;
    frequency: "once" | "monthly";
    amount: number;
    currency: string;
    partner_share: number;
    status: ServiceStatus;
    /** The service has moved to another partner; this is the partner's last share. */
    former: boolean;
  }[];
  lines: LedgerLine[];
};

export type Expense = {
  id: string;
  title: string;
  category: string;
  client_id: string | null;
  client_name: string | null;
  amount: number;
  currency: string;
  expense_date: string;
  paid: boolean;
  note: string | null;
};
export type ExpenseList = { rows: Expense[]; month_total: Total[]; unpaid_total: Total[] };

const qs = (o: Record<string, string | undefined>) => {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(o)) if (v) p.set(k, v);
  const s = p.toString();
  return s ? `?${s}` : "";
};

export const useCurrencies = () =>
  useQuery({ queryKey: ["currencies"], queryFn: () => api<Currency[]>("GET", "/api/currencies"), staleTime: Infinity });
export const useClients = () => useQuery({ queryKey: ["clients"], queryFn: () => api<Client[]>("GET", "/api/clients") });
export const useClient = (id: string) =>
  useQuery({ queryKey: ["client", id], queryFn: () => api<Client>("GET", `/api/clients/${id}`) });
export const useServices = (clientId?: string) =>
  useQuery({
    queryKey: ["services", clientId ?? ""],
    queryFn: () => api<Service[]>("GET", `/api/services${qs({ client_id: clientId })}`),
  });
export const useService = (id: string | null) =>
  useQuery({
    queryKey: ["service", id],
    queryFn: () => api<Service>("GET", `/api/services/${id}`),
    enabled: !!id,
  });
export const useCharges = (f: ChargeFilter, enabled = true) =>
  useQuery({ queryKey: ["charges", f], queryFn: () => api<ChargeList>("GET", `/api/charges${qs(f)}`), enabled });
export const useCharge = (id: string | null) =>
  useQuery({ queryKey: ["charge", id], queryFn: () => api<Charge>("GET", `/api/charges/${id}`), enabled: !!id });
export const usePaymentHistory = () =>
  useQuery({ queryKey: ["payments"], queryFn: () => api<HistoryEntry[]>("GET", "/api/payments") });
export const usePartners = () =>
  useQuery({ queryKey: ["partners"], queryFn: () => api<PartnerRow[]>("GET", "/api/partners") });
export const usePartner = (id: string) =>
  useQuery({ queryKey: ["partner", id], queryFn: () => api<PartnerDetail>("GET", `/api/partners/${id}`) });
export const useExpenses = (month?: string) =>
  useQuery({
    queryKey: ["expenses", month ?? ""],
    queryFn: () => api<ExpenseList>("GET", `/api/expenses${qs({ month })}`),
  });

const MONEY_KEYS = new Set([
  "clients",
  "client",
  "services",
  "service",
  "charges",
  "charge",
  "payments",
  "partners",
  "partner",
  "expenses",
  "requests",
  "request",
  "request-targets",
  "notifications",
  "files",
  "settings",
  "tasks",
  "reminders",
  "recurring",
  "users",
  "audit",
]);

/**
 * A write with a stable `request_id`: retries and double clicks reuse it, so the server
 * returns the first result. Call `fresh()` when a form opens; success also renews it.
 */
export function useWrite<TBody extends object, TResult>(method: string) {
  const qc = useQueryClient();
  const rid = useRef<string>(crypto.randomUUID());
  // The write the current id was first sent with: a retry of the same write reuses the id,
  // a changed target or body gets a new one, so a replay can never answer for another write.
  const sent = useRef<string | null>(null);
  const [pending, setPending] = useState(false);
  const fresh = useCallback(() => {
    rid.current = crypto.randomUUID();
    sent.current = null;
  }, []);
  const run = useCallback(
    async (path: string, body: TBody): Promise<TResult> => {
      setPending(true);
      const key = JSON.stringify([path, body]);
      if (sent.current !== null && sent.current !== key) rid.current = crypto.randomUUID();
      sent.current = key;
      try {
        const out = await api<TResult>(method, path, { ...body, request_id: rid.current });
        rid.current = crypto.randomUUID();
        sent.current = null;
        // Refresh in the background: the write is done, so a slow or failing refetch must not hold the form.
        void qc.invalidateQueries({ predicate: (q) => MONEY_KEYS.has(String(q.queryKey[0])) });
        return out;
      } finally {
        setPending(false);
      }
    },
    [method, qc],
  );
  return { run, pending, fresh };
}
