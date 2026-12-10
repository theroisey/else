import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, screen, within } from "@testing-library/react";
import { meAs, mockApi, renderAt } from "../../test-utils";
import type { Charge } from "../../api/money";
import { TodayPage } from "./TodayPage";

beforeEach(() => vi.setSystemTime(new Date(2026, 11, 9, 9)));
afterEach(() => {
  vi.useRealTimers();
  cleanup();
  vi.unstubAllGlobals();
});

const charge = (id: string, amount: number, currency: string, status: Charge["status"], due = "2026-11-01"): Charge => ({
  id,
  client_id: "A",
  client_name: "Alfa Kozmetik",
  service_id: null,
  period: null,
  description: `Bakım ${id}`,
  due_date: due,
  amount,
  currency,
  net_paid: 0,
  remaining: amount,
  status,
});

const empty = { rows: [], remaining: [] };
const requests = {
  rows: [
    {
      id: "r1",
      number: 1004,
      title: "Sepet hatası",
      type: "bug",
      priority: "normal",
      client_id: "A",
      client_name: "Alfa Kozmetik",
      target: "dev",
      partner_id: null,
      partner_name: null,
      assignee_id: null,
      assignee_name: null,
      status: "new",
      last_at: "2026-12-01T10:00:00Z",
      unread: 0,
    },
    {
      id: "r2",
      number: 1005,
      title: "Çalışan iş",
      type: "bug",
      priority: "normal",
      client_id: "A",
      client_name: "Alfa Kozmetik",
      target: "dev",
      partner_id: null,
      partner_name: null,
      assignee_id: null,
      assignee_name: null,
      status: "working",
      last_at: "2026-12-01T10:00:00Z",
      unread: 0,
    },
  ],
  counts: {},
};

function adminApi() {
  return mockApi({
    "GET /api/charges?status=open": {
      rows: [charge("c1", 100000, "EUR", "overdue"), charge("c2", 50000, "TRY", "pending", "2026-12-20")],
      remaining: [
        { currency: "EUR", amount: 100000 },
        { currency: "TRY", amount: 50000 },
      ],
    },
    "GET /api/charges?status=overdue": { rows: [charge("c1", 100000, "EUR", "overdue")], remaining: [{ currency: "EUR", amount: 100000 }] },
    "GET /api/payments?month=2026-12": [
      { kind: "payment", date: "2026-12-02", amount: 30000, currency: "EUR", description: "x", charge_id: "c9" },
      { kind: "refund", date: "2026-12-03", amount: 5000, currency: "EUR", description: "x", charge_id: "c9" },
    ],
    "GET /api/partners": [
      {
        id: "p1",
        name: "Can",
        email: "c@x.test",
        status: "active",
        clients: [],
        balances: [{ currency: "EUR", earning: 0, paid_out: 0, paid_in: 0, balance: 12000 }],
      },
    ],
    "GET /api/requests?filter=open": requests,
    "GET /api/tasks": { items: [] },
    "GET /api/reminders": { items: [] },
  });
}

describe("Today", () => {
  it("admin_today_kpis_per_currency", async () => {
    adminApi();
    renderAt("/", "/", <TodayPage me={meAs("admin", { today: "2026-12-09" })} />);
    expect(await screen.findByRole("heading", { name: "Günaydın, Ayşe" })).toBeInTheDocument();
    expect(screen.getByText("Çarşamba, 9 Aralık 2026")).toBeInTheDocument();
    const open = (await screen.findByText("Müşterilerden alınacak")).closest(".kpi") as HTMLElement;
    expect(await within(open).findByText("€1.000,00")).toBeInTheDocument();
    expect(within(open).getByText("₺500,00")).toBeInTheDocument();
    const month = screen.getByText("Aralık tahsilatı").closest(".kpi") as HTMLElement;
    expect(await within(month).findByText("€250,00")).toBeInTheDocument();
    expect(within(month).getByText("1 ödeme · 1 iade")).toBeInTheDocument();
    const owe = screen.getByText("Ortaklara ödenecek").closest(".kpi") as HTMLElement;
    expect(await within(owe).findByText("€120,00")).toBeInTheDocument();
    expect(await screen.findByText("Sepet hatası")).toBeInTheDocument();
    expect(screen.queryByText("Çalışan iş")).not.toBeInTheDocument();
    // Client names are shown in full, never cut to their first word.
    expect(screen.getByText("Alfa Kozmetik")).toBeInTheDocument();
    expect(screen.getByText(/#1004 · Alfa Kozmetik ·/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Ödeme gir" })).toBeInTheDocument();
  });

  it("today_in_view_as_has_no_write_buttons", async () => {
    adminApi();
    renderAt("/", "/", <TodayPage me={meAs("admin", { view_as: { id: "x", name: "Can Ortak", role: "admin" } as never })} />);
    await screen.findByText("Müşterilerden alınacak");
    expect(screen.queryByRole("button", { name: "Ödeme gir" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Talep" })).not.toBeInTheDocument();
  });

  it("partner_today_shows_own_balance", async () => {
    mockApi({
      "GET /api/partners/me": {
        id: "me",
        name: "Ayşe Demir",
        email: "a@x.test",
        services: [],
        ledger: [],
        balances: [{ currency: "EUR", earning: 0, paid_out: 0, paid_in: 0, balance: 34000 }],
      },
      "GET /api/charges?status=open": empty,
      "GET /api/charges?status=overdue": empty,
      "GET /api/requests?filter=open": requests,
      "GET /api/tasks": { items: [] },
      "GET /api/reminders": { items: [] },
    });
    renderAt("/", "/", <TodayPage me={meAs("partner")} />);
    const bal = (await screen.findByText("Bakiyeniz · EUR")).closest(".kpi") as HTMLElement;
    expect(within(bal).getByText("€340,00")).toBeInTheDocument();
    expect(within(bal).getByText("Roisey size ödeyecek")).toBeInTheDocument();
    expect(screen.getByText("Müşterilerinizin talepleri")).toBeInTheDocument();
    expect(await screen.findByText("Çalışan iş")).toBeInTheDocument();
  });

  it("client_today_shows_open_balance_and_requests", async () => {
    mockApi({
      "GET /api/charges?status=all": {
        rows: [charge("c1", 100000, "EUR", "overdue"), { ...charge("c3", 2000, "EUR", "paid"), remaining: 0 }],
        remaining: [],
      },
      "GET /api/payments": [
        { kind: "refund", date: "2026-12-03", amount: 500, currency: "EUR", description: "Alan adı", charge_id: "c3" },
        { kind: "payment", date: "2026-12-02", amount: 2000, currency: "EUR", description: "Alan adı", charge_id: "c3" },
      ],
      "GET /api/requests?filter=all": requests,
    });
    renderAt("/", "/", <TodayPage me={meAs("client")} />);
    expect(await screen.findByRole("heading", { name: "Hoş geldiniz, Ayşe" })).toBeInTheDocument();
    const bal = screen.getByText("Açık bakiye").closest(".kpi") as HTMLElement;
    expect(await within(bal).findByText("€1.000,00")).toBeInTheDocument();
    const reqs = screen.getByText("Açık talepler").closest(".kpi") as HTMLElement;
    expect(await within(reqs).findByText("2")).toBeInTheDocument();
    const refund = screen.getByText("−€5,00").closest("li") as HTMLElement;
    expect(within(refund).getByText(/iade/)).toBeInTheDocument();
    expect(refund.querySelector(".ico.refund")).not.toBeNull();
    expect(screen.getByText("€20,00")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Yeni talep" })).toBeInTheDocument();
  });
});

describe("Today in English", () => {
  it("renders the admin screen in en", async () => {
    const { setLocale } = await import("../../i18n");
    setLocale("en");
    try {
      adminApi();
      renderAt("/", "/", <TodayPage me={meAs("admin", { locale: "en" })} />);
      expect(await screen.findByRole("heading", { name: "Good morning, Ayşe" })).toBeInTheDocument();
      expect(screen.getByText("Wednesday, 9 December 2026")).toBeInTheDocument();
      const open = screen.getByText("Due from clients").closest(".kpi") as HTMLElement;
      expect(await within(open).findByText("€1,000.00")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Enter payment" })).toBeInTheDocument();
    } finally {
      setLocale("tr");
    }
  });
});
