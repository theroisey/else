import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { meAs, mockApi, renderAt } from "../../test-utils";
import { PartnerView } from "./PartnerView";
import { MoveDialog } from "./MoveDialog";
import { ExpensesPage } from "../expenses/ExpensesPage";
import type { PartnerDetail } from "../../api/money";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const detail = (balance: number): PartnerDetail => ({
  id: "p1",
  name: "Selin Kaya",
  email: "s@x.test",
  balances: [{ currency: "EUR", earning: 3000, paid_out: 3000 - balance, paid_in: 0, balance }],
  services: [],
  lines: [],
});

describe("PartnerView", () => {
  it.each([
    [0, "Hesap denk", "Hesap denk"],
    [1500, "Roisey borçlu", "Roisey size ödeyecek"],
    [-3000, "Ortak borçlu", "Roisey’e ödenecek"],
  ])("balance %i reads '%s' for admins and '%s' for the partner", (balance, admin, own) => {
    renderAt("/", "/", <PartnerView p={detail(balance)} own={false} />);
    expect(screen.getByText(admin)).toBeInTheDocument();
    cleanup();
    renderAt("/", "/", <PartnerView p={detail(balance)} own />);
    expect(screen.getByText(own)).toBeInTheDocument();
    expect(screen.getByText("Bakiyeniz · EUR")).toBeInTheDocument();
  });
});

describe("PartnerView services", () => {
  it("marks a handed-over service as former", () => {
    const p = {
      ...detail(0),
      services: [
        { client_name: "Alfa", name: "Reklam", frequency: "monthly" as const, amount: 10000, currency: "EUR", partner_share: 3000, status: "active" as const, former: true },
      ],
    };
    renderAt("/", "/", <PartnerView p={p} own={false} />);
    expect(screen.getByText("Devredildi")).toBeInTheDocument();
  });
});

describe("MoveDialog", () => {
  it("posts both directions", async () => {
    const calls = mockApi({
      "GET /api/partners": [{ id: "p1", name: "Selin Kaya", email: "s@x.test", status: "active", clients: [], balances: [] }],
      "POST /api/partner-moves": detail(0),
    });
    renderAt("/", "/", <MoveDialog open partnerId="p1" onClose={() => {}} />);
    fireEvent.change(await screen.findByLabelText("Tutar"), { target: { value: "15,00" } });
    fireEvent.click(screen.getByRole("button", { name: "Kaydet" }));
    await waitFor(() => expect(calls.filter((c) => c.method === "POST")).toHaveLength(1));
    fireEvent.click(screen.getByLabelText("Ortak → Roisey"));
    fireEvent.change(screen.getByLabelText("Tutar"), { target: { value: "7" } });
    fireEvent.click(screen.getByRole("button", { name: "Kaydet" }));
    await waitFor(() => expect(calls.filter((c) => c.method === "POST")).toHaveLength(2));
    const posts = calls.filter((c) => c.method === "POST").map((c) => c.body as Record<string, unknown>);
    expect(posts[0]).toMatchObject({ partner_id: "p1", direction: "roisey_to_partner", amount: 1500, currency: "EUR" });
    expect(posts[1]).toMatchObject({ direction: "partner_to_roisey", amount: 700 });
  });
});

describe("ExpensesPage", () => {
  it("marks an expense paid", async () => {
    const row = {
      id: "e1",
      title: "Sunucu",
      category: "Altyapı",
      client_id: null,
      client_name: null,
      amount: 120000,
      currency: "TRY",
      expense_date: "2026-12-01",
      paid: false,
      note: null,
    };
    let paid = false;
    const calls = mockApi({
      "GET /api/expenses": () => ({
        status: 200,
        body: { rows: [{ ...row, paid }], month_total: [], unpaid_total: paid ? [] : [{ currency: "TRY", amount: 120000 }] },
      }),
      "GET /api/clients": [],
      "POST /api/expenses/e1/paid": () => {
        paid = true;
        return { status: 200, body: { ...row, paid: true } };
      },
    });
    renderAt("/expenses", "/expenses", <ExpensesPage me={meAs("admin")} />);
    fireEvent.click(await screen.findByRole("button", { name: /Ödendi/ }));
    await waitFor(() => expect(calls.some((c) => c.path === "/api/expenses/e1/paid")).toBe(true));
    await waitFor(() => expect(screen.queryByRole("button", { name: /Ödendi/ })).toBeNull());
    expect(screen.getByText("Ödendi", { selector: ".bd" })).toBeInTheDocument();
  });
});
