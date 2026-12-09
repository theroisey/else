import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, screen } from "@testing-library/react";
import { meAs, mockApi, renderAt } from "../../test-utils";
import { ClientsPage } from "./ClientsPage";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const clients = [
  {
    id: "A",
    name: "Alfa Kozmetik",
    archived: false,
    open: [
      { currency: "EUR", amount: 600000 },
      { currency: "TRY", amount: 50000 },
    ],
    overdue: [],
    open_requests: 0,
  },
];

describe("ClientsPage", () => {
  it("admin sees the new client button and per-currency balances", async () => {
    mockApi({ "GET /api/clients": clients, "GET /api/services": [] });
    renderAt("/clients", "/clients", <ClientsPage me={meAs("admin")} />);
    expect(await screen.findByText("Alfa Kozmetik")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Yeni müşteri/ })).toBeInTheDocument();
    expect(screen.getByText("€6.000,00")).toBeInTheDocument();
    expect(screen.getByText("₺500,00")).toBeInTheDocument();
  });

  it("partner sees no new client button", async () => {
    mockApi({ "GET /api/clients": clients, "GET /api/services": [] });
    renderAt("/clients", "/clients", <ClientsPage me={meAs("partner")} />);
    expect(await screen.findByText("Alfa Kozmetik")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Yeni müşteri/ })).toBeNull();
    expect(screen.getByRole("heading", { name: "Müşterilerim" })).toBeInTheDocument();
  });
});
