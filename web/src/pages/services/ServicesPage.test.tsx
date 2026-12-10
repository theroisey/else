import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { meAs, mockApi, renderAt } from "../../test-utils";
import { ServicesPage } from "./ServicesPage";
import { NewServiceDialog } from "./NewServiceDialog";
import { ServiceDialog } from "./ServiceDialog";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const service = {
  id: "s1",
  client_id: "A",
  client_name: "Alfa Kozmetik",
  name: "Reklam yönetimi",
  frequency: "monthly",
  start_date: "2026-09-01",
  end_date: null,
  status: "active",
  current: { effective_from: "2026-09-01", amount: 1250000, currency: "EUR" },
  next_charge_date: "2027-01-01",
};

describe("ServicesPage", () => {
  it("client sees cards with the next charge date and no partner text", async () => {
    mockApi({ "GET /api/services": [service] });
    renderAt("/services", "/services", <ServicesPage me={meAs("client")} />);
    expect(await screen.findByText("Reklam yönetimi")).toBeInTheDocument();
    expect(screen.getByText("Sonraki borç")).toBeInTheDocument();
    expect(screen.getByText("1 Oca 2027")).toBeInTheDocument();
    expect(document.body.textContent).not.toMatch(/Ortak|pay/i);
  });
});

describe("NewServiceDialog", () => {
  const routes = {
    "GET /api/clients": [{ id: "A", name: "Alfa Kozmetik", archived: false, open: [], overdue: [], open_requests: 0 }],
    "GET /api/partners": [],
    "GET /api/currencies": [{ code: "EUR", exponent: 2, selectable: true }],
  };

  it("snaps a monthly start to the 1st of the month", async () => {
    const calls = mockApi({ ...routes, "POST /api/services": service });
    renderAt("/", "/", <NewServiceDialog open onClose={() => {}} clientId="A" />);
    fireEvent.change(await screen.findByLabelText("Hizmet adı"), { target: { value: "Reklam" } });
    fireEvent.change(screen.getByLabelText("Tutar"), { target: { value: "12.500,00" } });
    fireEvent.change(screen.getByLabelText("Başlangıç"), { target: { value: "2026-12-15" } });
    fireEvent.click(screen.getByRole("button", { name: "Hizmeti oluştur" }));
    await waitFor(() => expect(calls.some((c) => c.method === "POST")).toBe(true));
    const post = calls.find((c) => c.method === "POST")!;
    expect(post.body).toMatchObject({ client_id: "A", frequency: "monthly", start_date: "2026-12-01", amount: 1250000, currency: "EUR" });
  });

  it("treats a zero share without a partner as no share", async () => {
    const calls = mockApi({ ...routes, "POST /api/services": service });
    renderAt("/", "/", <NewServiceDialog open onClose={() => {}} clientId="A" />);
    fireEvent.change(await screen.findByLabelText("Hizmet adı"), { target: { value: "Reklam" } });
    fireEvent.change(screen.getByLabelText("Tutar"), { target: { value: "100" } });
    fireEvent.change(screen.getByLabelText("Ortağın payı"), { target: { value: "0" } });
    fireEvent.click(screen.getByRole("button", { name: "Hizmeti oluştur" }));
    await waitFor(() => expect(calls.some((c) => c.method === "POST")).toBe(true));
    expect(calls.find((c) => c.method === "POST")!.body).toMatchObject({ partner_id: null, partner_share: 0 });
  });

  it("rejects a partner share above the amount without a request", async () => {
    const calls = mockApi({
      ...routes,
      "GET /api/partners": [{ id: "p1", name: "Selin Kaya", email: "s@x.test", status: "active", clients: [], balances: [] }],
    });
    renderAt("/", "/", <NewServiceDialog open onClose={() => {}} clientId="A" />);
    fireEvent.change(await screen.findByLabelText("Hizmet adı"), { target: { value: "Reklam" } });
    fireEvent.change(screen.getByLabelText("Tutar"), { target: { value: "100" } });
    fireEvent.change(screen.getByLabelText("Ortağın payı"), { target: { value: "101" } });
    fireEvent.click(screen.getByRole("button", { name: "Hizmeti oluştur" }));
    expect(await screen.findByRole("status")).toHaveTextContent("Ortağın payı hizmet tutarını aşamaz");
    expect(calls.some((c) => c.method === "POST")).toBe(false);
  });
});

describe("ServiceDialog", () => {
  it("posts a price change from the 1st of the chosen month", async () => {
    const detail = { ...service, terms: [service.current] };
    const calls = mockApi({ "GET /api/services/s1": detail, "POST /api/services/s1/terms": detail });
    renderAt("/", "/", <ServiceDialog id="s1" onClose={() => {}} />);
    fireEvent.change(await screen.findByLabelText("Yeni tutar"), { target: { value: "15.000,00" } });
    fireEvent.change(screen.getByLabelText("Geçerlilik"), { target: { value: "2027-02-17" } });
    fireEvent.click(screen.getByRole("button", { name: "Fiyatı kaydet" }));
    await waitFor(() => expect(calls.some((c) => c.method === "POST")).toBe(true));
    expect(calls.find((c) => c.method === "POST")!.body).toMatchObject({ effective_from: "2027-02-01", amount: 1500000 });
  });

  it("renames the service and keeps the button off until the name changes", async () => {
    const detail = { ...service, terms: [service.current] };
    const calls = mockApi({ "GET /api/services/s1": detail, "POST /api/services/s1/name": { ...detail, name: "Sosyal medya" } });
    renderAt("/", "/", <ServiceDialog id="s1" onClose={() => {}} />);
    const field = await screen.findByLabelText("Hizmet adı");
    expect((field as HTMLInputElement).value).toBe("Reklam yönetimi");
    const save = screen.getByRole("button", { name: "Adı kaydet" });
    expect(save).toBeDisabled();
    fireEvent.change(field, { target: { value: "   " } });
    expect(save).toBeDisabled();
    fireEvent.change(field, { target: { value: "  Sosyal medya " } });
    expect(save).toBeEnabled();
    fireEvent.click(save);
    await waitFor(() => expect(calls.some((c) => c.path === "/api/services/s1/name")).toBe(true));
    const post = calls.find((c) => c.path === "/api/services/s1/name")!;
    expect(post.body).toMatchObject({ name: "Sosyal medya" });
    expect(await screen.findByText("Hizmet adı kaydedildi")).toBeTruthy();
  });

  it("does not offer a rename for an ended service", async () => {
    const detail = { ...service, status: "ended", terms: [service.current] };
    mockApi({ "GET /api/services/s1": detail });
    renderAt("/", "/", <ServiceDialog id="s1" onClose={() => {}} />);
    await screen.findByText("Alfa Kozmetik");
    expect(screen.queryByLabelText("Hizmet adı")).toBeNull();
  });

  it("sends one status change for a double click", async () => {
    const detail = { ...service, terms: [service.current] };
    const calls = mockApi({ "GET /api/services/s1": detail, "POST /api/services/s1/status": { ...detail, status: "ended" } });
    renderAt("/", "/", <ServiceDialog id="s1" onClose={() => {}} />);
    const end = await screen.findByRole("button", { name: "Sonlandır" });
    fireEvent.click(end);
    fireEvent.click(end);
    await waitFor(() => expect(calls.some((c) => c.method === "POST")).toBe(true));
    await new Promise((r) => setTimeout(r, 50));
    expect(calls.filter((c) => c.method === "POST")).toHaveLength(1);
  });
});
