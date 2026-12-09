import { useQuery } from "@tanstack/react-query";
import { api } from "./client";

export type Task = {
  id: string;
  title: string;
  client_id: string | null;
  client_name: string | null;
  assignee_id: string;
  assignee_name: string;
  due_date: string | null;
  group: string;
  done: boolean;
  request_id: string | null;
  request_number: number | null;
};

export type Reminder = {
  id: string;
  text: string;
  /** UTC, `YYYY-MM-DDTHH:MM:SSZ`. */
  at: string;
  owner_id: string;
  owner_name: string;
  client_id: string | null;
  client_name: string | null;
  fired: boolean;
  done: boolean;
};

export type Freq = "daily" | "weekly" | "monthly";
export type RuleFields = { freq: Freq; interval: number; weekday: number | null; monthday: number | null };
export type Recurring = RuleFields & {
  id: string;
  title: string;
  assignee_id: string;
  assignee_name: string;
  client_id: string | null;
  client_name: string | null;
  next_date: string;
  active: boolean;
};

export type Person = { id: string; name: string };

export const useTasks = (clientId?: string) =>
  useQuery({
    queryKey: ["tasks", clientId ?? ""],
    queryFn: () => api<{ items: Task[] }>("GET", clientId ? `/api/tasks?client_id=${clientId}` : "/api/tasks"),
    select: (d) => d.items,
  });
/** Open reminders; polled so a reminder that fires shows up in the nav count (spec §8). */
export const useReminders = (enabled = true) =>
  useQuery({
    queryKey: ["reminders"],
    queryFn: () => api<{ items: Reminder[] }>("GET", "/api/reminders"),
    select: (d) => d.items,
    enabled,
    refetchInterval: 60_000,
  });
export const useRecurring = () =>
  useQuery({ queryKey: ["recurring"], queryFn: () => api<{ items: Recurring[] }>("GET", "/api/recurring"), select: (d) => d.items });
/** Who a task may be assigned to: active and invited admins and partners, or only the partner. */
export const useAssignees = () => useQuery({ queryKey: ["task-assignees"], queryFn: () => api<Person[]>("GET", "/api/tasks/assignees") });
