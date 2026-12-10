import { afterEach, describe, expect, it, vi } from "vitest";
import { useState } from "react";
import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { meAs, mockApi, renderAt } from "../../test-utils";
import { ChargesPage } from "./ChargesPage";
import { ChargeDialog } from "./ChargeDialog";
import { PayDialog } from "./PayDialog";
import { RefundDialog } from "./RefundDialog";
import type { Charge } from "../../api/money";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const charge: Charge = {
  id: "k1",
  client_id: "A",
  client_name: "Alfa Kozmetik",
  service_id: null,
  period: null,
  description: "Ek tasarım",
  due_date: "2099-01-01",
  amount: 1000000,
  currency: "EUR",
  net_paid: 400000,
  remaining: 600000,
  status: "partial",
  entries: [{ kind: "payment", id: "p1", payment_id: null, date: "2026-12-01", amount: 400000 }],
};

describe("PayDialog", () => {
  it("prefills the remainder and blocks an overpayment locally", async () => {
    const calls = mockApi({});
    renderAt("/", "/", <PayDialog open charge={charge} onClose={() => {}} />);
    const amount = await screen.findByLabelText("Tutar (EUR)");
    expect(amount).toHaveValue("6000,00");
    fireEvent.change(amount, { target: { value: "6000,01" } });
    fireEvent.click(screen.getByRole("button", { name: "Ödemeyi kaydet" }));
    expect(await screen.findByRole("status")).toHaveTextContent("Ödeme kalan tutarı aşamaz");
    expect(calls.filter((c) => c.method === "POST")).toHaveLength(0);
  });

  it("shows the same message when the server says 409", async () => {
    mockApi({ "POST /api/charges/k1/payments": () => ({ status: 409, body: { error: "exceeds_remaining" } }) });
    renderAt("/", "/", <PayDialog open charge={charge} onClose={() => {}} />);
    fireEvent.click(await screen.findByRole("button", { name: "Ödemeyi kaydet" }));
    expect(await screen.findByRole("status")).toHaveTextContent("Ödeme kalan tutarı aşamaz");
  });
});

describe("RefundDialog", () => {
  it("requires a reason", async () => {
    const calls = mockApi({});
    renderAt("/", "/", <RefundDialog charge={charge} onClose={() => {}} />);
    fireEvent.change(await screen.findByLabelText("İade tutarı"), { target: { value: "100" } });
    fireEvent.click(screen.getByRole("button", { name: "İadeyi kaydet" }));
    expect(await screen.findByRole("status")).toHaveTextContent("İade sebebini yazın");
    expect(calls.filter((c) => c.method === "POST")).toHaveLength(0);
  });

  it("refunds the chosen payment", async () => {
    const calls = mockApi({ "POST /api/payments/p1/refunds": charge });
    renderAt("/", "/", <RefundDialog charge={charge} onClose={() => {}} />);
    fireEvent.change(await screen.findByLabelText("İade tutarı"), { target: { value: "100" } });
    fireEvent.change(screen.getByLabelText("Sebep"), { target: { value: "Hatalı ödeme" } });
    fireEvent.click(screen.getByRole("button", { name: "İadeyi kaydet" }));
    await waitFor(() => expect(calls.some((c) => c.method === "POST")).toBe(true));
    expect(calls.find((c) => c.method === "POST")!.body).toMatchObject({ amount: 10000, reason: "Hatalı ödeme" });
  });
});

describe("ChargesPage", () => {
  it("maps filters to query params and shows remaining per currency", async () => {
    const list = {
      rows: [charge],
      remaining: [
        { currency: "EUR", amount: 600000 },
        { currency: "TRY", amount: 70000 },
      ],
    };
    const calls = mockApi({
      "GET /api/charges?status=open": list,
      "GET /api/charges?status=open&currency=TRY": list,
      "GET /api/clients": [],
    });
    renderAt("/charges", "/charges", <ChargesPage me={meAs("admin")} />);
    expect(await screen.findByText("€6.000,00 · ₺700,00")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Para birimi/ }));
    fireEvent.click(screen.getByRole("option", { name: "TRY" }));
    await waitFor(() => expect(calls.some((c) => c.path === "/api/charges?status=open&currency=TRY")).toBe(true));
  });
});

describe("ChargeDialog", () => {
  it("offers cancel only to admins and only with nothing paid", async () => {
    const unpaid = { ...charge, net_paid: 0, remaining: 1000000, status: "pending" as const, entries: [] };
    mockApi({ "GET /api/charges/k1": unpaid });
    renderAt("/", "/", <ChargeDialog me={meAs("admin")} id="k1" onClose={() => {}} />);
    expect(await screen.findByRole("button", { name: "Borcu iptal et" })).toBeInTheDocument();
    cleanup();
    mockApi({ "GET /api/charges/k1": charge });
    renderAt("/", "/", <ChargeDialog me={meAs("admin")} id="k1" onClose={() => {}} />);
    expect(await screen.findByRole("button", { name: /İade/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Borcu iptal et" })).toBeNull();
    cleanup();
    mockApi({ "GET /api/charges/k1": { ...unpaid } });
    renderAt("/", "/", <ChargeDialog me={meAs("client")} id="k1" onClose={() => {}} />);
    expect(await screen.findByText("Ek tasarım")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Borcu iptal et" })).toBeNull();
    expect(screen.queryByRole("button", { name: /Ödeme gir/ })).toBeNull();
  });
});

describe("ChargesPage in German", () => {
  it("renders headings, filters and amounts in de", async () => {
    const { setLocale } = await import("../../i18n");
    setLocale("de");
    try {
      mockApi({
        "GET /api/charges?status=open": { rows: [charge], remaining: [{ currency: "EUR", amount: 600000 }] },
        "GET /api/clients": [],
      });
      renderAt("/charges", "/charges", <ChargesPage me={meAs("admin")} />);
      expect(await screen.findByRole("heading", { name: "Forderungen und Zahlungen" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Zahlung erfassen" })).toBeInTheDocument();
      expect((await screen.findAllByText(/6\.000,00\s€/)).length).toBeGreaterThan(0);
      const text = [...document.querySelectorAll("body *")]
        .filter((e) => !e.children.length)
        .map((e) => e.textContent)
        .join(" | ");
      expect(text.replace(/Alfa Kozmetik|Alfa|Ek tasarım/g, "")).not.toMatch(/[çğıöşüÇĞİÖŞÜ]|Tutar|Kalan|Durum|Vade/);
    } finally {
      setLocale("tr");
    }
  });
});

describe("ChargeDialog closing", () => {
  it("keeps its content while it animates closed", async () => {
    mockApi({ "GET /api/charges/k1": charge });
    function Harness() {
      const [id, setId] = useState<string | null>("k1");
      return (
        <>
          <button onClick={() => setId(null)}>kapat</button>
          <ChargeDialog me={meAs("admin")} id={id} onClose={() => setId(null)} />
        </>
      );
    }
    renderAt("/", "/", <Harness />);
    expect((await screen.findAllByText("Ek tasarım")).length).toBeGreaterThan(0);
    fireEvent.click(screen.getByText("kapat"));
    const closing = document.querySelector("dialog.closing");
    expect(closing).not.toBeNull();
    expect(closing).toHaveTextContent("Ek tasarım");
  });
});
