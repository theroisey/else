import type { ReactNode } from "react";
import { useNavigate } from "react-router";
import { faArrowLeft, faCircleExclamation } from "@fortawesome/free-solid-svg-icons";
import { ApiError, serverToday, type Me, type Role } from "../api/client";
import { errorText, t } from "../i18n";
import { Icon } from "../ui/Icon";
import { useToast } from "../ui/Toast";
import { Badge } from "../ui/Badge";
import type { ChargeStatus, ServiceStatus } from "../api/money";

/** Month name, 0-based, in the active locale. */
export const monthName = (i: number) => t("cal.months").split(",")[i];
/** Short month name, 0-based, in the active locale. */
export const monthShort = (i: number) => t("cal.monthsShort").split(",")[i];

const pad = (n: number) => String(n).padStart(2, "0");
const toD = (iso: string) => {
  const [y, m, d] = iso.slice(0, 10).split("-").map(Number);
  return new Date(y, m - 1, d);
};

/** Browser-local today as YYYY-MM-DD. The server checks dates against APP_TIMEZONE. */
export const todayIso = () => {
  const server = serverToday();
  if (server) return server;
  const d = new Date();
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
};
export const monthStart = (iso: string) => iso.slice(0, 8) + "01";
export const addMonths = (iso: string, n: number) => {
  const d = toD(iso);
  const x = new Date(d.getFullYear(), d.getMonth() + n, 1);
  return `${x.getFullYear()}-${pad(x.getMonth() + 1)}-01`;
};
export const daysBetween = (a: string, b: string) => Math.round((toD(b).getTime() - toD(a).getTime()) / 864e5);

/** Demo `fd`: `8 Ara 2026`. */
export const fd = (iso: string | null | undefined) => {
  if (!iso) return "—";
  const d = toD(iso);
  return `${d.getDate()} ${monthShort(d.getMonth())} ${d.getFullYear()}`;
};
export const monthLabel = (period: string) => {
  const [y, m] = period.split("-").map(Number);
  return `${monthName(m - 1)} ${y}`;
};

export const initials = (n: string) =>
  n
    .replace(/[^A-Za-zÇĞİÖŞÜçğıöşü ]/g, "")
    .split(" ")
    .filter(Boolean)
    .slice(0, 2)
    .map((w) => w[0])
    .join("")
    .toLocaleUpperCase("tr");
export const short = (n: string) => n.split(" ")[0];

export function Av({ name, role, sm }: { name: string; role?: Role; sm?: boolean }) {
  const cls = ["av", sm ? "sm" : "", role === "admin" ? "a" : role === "partner" ? "p" : ""].filter(Boolean).join(" ");
  return (
    <span className={cls} title={name}>
      {initials(name)}
    </span>
  );
}

/** Client avatar: square initials. */
export const Cav = ({ name }: { name: string }) => <span className="av cav">{initials(name)}</span>;

export function Head({ title, sub, children }: { title: string; sub?: ReactNode; children?: ReactNode }) {
  return (
    <header className="ph">
      <div>
        <h1>{title}</h1>
        {sub && <p>{sub}</p>}
      </div>
      <div className="acts">{children}</div>
    </header>
  );
}

export function Card({ title, link, children }: { title?: ReactNode; link?: ReactNode; children: ReactNode }) {
  return (
    <section className="card">
      {title && (
        <header className="ch">
          <h2>{title}</h2>
          {link}
        </header>
      )}
      <div className="cb flush">{children}</div>
    </section>
  );
}

export function Back({ to, label }: { to: string; label: string }) {
  const nav = useNavigate();
  return (
    <button type="button" className="back" onClick={() => nav(to)}>
      <Icon icon={faArrowLeft} />
      {label}
    </button>
  );
}

/** Effective role: the viewed user's in view-as mode. */
export const roleOf = (me: Me): Role => me.view_as?.role ?? me.role;

/** Shows an API error as the demo's toast, in Turkish. */
export function useErrorToast() {
  const toast = useToast();
  return (e: unknown) => {
    const code = e instanceof ApiError ? e.code : "internal";
    toast(errorText(code), faCircleExclamation);
  };
}

export function ChargeBadge({ status, due }: { status: ChargeStatus; due: string }) {
  switch (status) {
    case "cancelled":
      return <Badge>{t("charge.cancelled")}</Badge>;
    case "paid":
      return <Badge tone="ok">{t("charge.paid")}</Badge>;
    case "overdue":
      return <Badge tone="da">{t("charge.daysLateN", { n: daysBetween(due, todayIso()) })}</Badge>;
    case "partial":
      return <Badge tone="wa">{t("charge.partial")}</Badge>;
    default:
      return <Badge>{t("charge.pending")}</Badge>;
  }
}

export function ServiceBadge({ status }: { status: ServiceStatus }) {
  if (status === "active") return <Badge tone="ok">{t("service.active")}</Badge>;
  if (status === "paused") return <Badge tone="wa">{t("service.paused")}</Badge>;
  return <Badge>{t("service.ended")}</Badge>;
}

/** Charge description with its period, e.g. `Reklam yönetimi · Aralık 2026`. */
export const chargeTitle = (c: { description: string; period: string | null }) =>
  c.period ? `${c.description} · ${monthLabel(c.period)}` : c.description;

/** `15 Ara 2026 10:00` for a UTC instant, in the office's timezone (the one it was entered in). */
export const when = (at: string, timeZone?: string) => {
  const parts = Object.fromEntries(
    new Intl.DateTimeFormat("en-CA", {
      timeZone,
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
      hourCycle: "h23",
    })
      .formatToParts(new Date(at))
      .map((p) => [p.type, p.value]),
  );
  return `${fd(`${parts.year}-${parts.month}-${parts.day}`)} ${parts.hour}:${parts.minute}`;
};

/** Demo `dayName`: "Çarşamba, 9 Aralık 2026". */
/** Greeting for the local hour: morning 05-11, afternoon 12-17, evening otherwise. */
export function greeting(name: string, hour = new Date().getHours()) {
  const key = hour >= 5 && hour < 12 ? "today.morning" : hour >= 12 && hour < 18 ? "today.afternoon" : "today.evening";
  return t(key, { name });
}

export function dayName(iso: string) {
  const [y, m, d] = iso.split("-").map(Number);
  const day = t("cal.days").split(",")[new Date(y, m - 1, d).getDay()];
  return t("cal.dayLong", { day, d, month: monthName(m - 1), y });
}
