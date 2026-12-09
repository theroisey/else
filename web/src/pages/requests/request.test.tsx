import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { meAs, mockApi, renderAt } from "../../test-utils";
import { RequestPage } from "./RequestPage";
import { todayIso } from "../common";
import type { RequestDetail, RequestItem } from "../../api/requests";
import type { Role } from "../../api/client";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const item = (over: Partial<RequestItem>): RequestItem => ({
  id: "i" + Math.random(),
  kind: "message",
  author_id: "c1",
  author_name: "Ceren Aksoy",
  author_role: "client",
  body: "Sepet açılmıyor.",
  event: null,
  delivery_result: null,
  created_at: "2026-12-01T09:00:00.000Z",
  files: [],
  ...over,
});

const detail = (over: Partial<RequestDetail> = {}): RequestDetail => ({
  id: "r1",
  number: 1004,
  client_id: "A",
  client_name: "Alfa Kozmetik",
  opened_by: "c1",
  opened_by_name: "Ceren Aksoy",
  target: "dev",
  partner_id: null,
  partner_name: null,
  assignee_id: null,
  assignee_name: null,
  title: "Sepet hatası",
  type: "bug",
  priority: "normal",
  status: "working",
  created_at: "2026-12-01T09:00:00Z",
  updated_at: "2026-12-01T09:00:00Z",
  items: [item({})],
  can_handle: false,
  requester_side: false,
  approval_deadline: null,
  ...over,
});

const delivered = (over: Partial<RequestDetail> = {}) =>
  detail({
    status: "approval",
    approval_deadline: "2026-12-12",
    items: [
      item({}),
      item({
        kind: "delivery",
        author_id: "a1",
        author_name: "Yiğit",
        author_role: "admin",
        body: "Düzeltildi.",
        created_at: "2026-12-02T10:00:00.000Z",
      }),
    ],
    ...over,
  });

function open(role: Role, d: RequestDetail, extra: Record<string, unknown> = {}) {
  const calls = mockApi({
    "GET /api/requests/r1": d,
    "POST /api/notifications/read": { marked: 0 },
    "GET /api/users": [
      { id: "a1", name: "Yiğit", role: "admin", status: "active" },
      { id: "a2", name: "Deniz", role: "admin", status: "active" },
      { id: "p1", name: "Mert Kaya", role: "partner", status: "active" },
    ],
    "GET /api/request-targets?client_id=A": [{ id: "p1", name: "Mert Kaya" }],
    ...extra,
  });
  renderAt("/requests/r1", "/requests/:id", <RequestPage me={meAs(role, { id: role === "admin" ? "a1" : "c1" })} />);
  return calls;
}

describe("RequestPage", () => {
  it("renders system events in Turkish and marks notifications read", async () => {
    const calls = open(
      "client",
      detail({
        items: [
          item({}),
          item({
            kind: "system",
            body: "",
            event: { e: "status", s: "working" },
            author_id: null,
          }),
        ],
      }),
    );
    expect(await screen.findByText(/Durum: Çalışılıyor/)).toBeInTheDocument();
    expect(screen.getByText("Müşteri")).toBeInTheDocument();
    await waitFor(() =>
      expect(calls.some((c) => c.path === "/api/notifications/read" && (c.body as { request: string }).request === "r1")).toBe(true),
    );
  });

  it("shows approve and revise to the requester side only", async () => {
    open("client", delivered({ requester_side: true, approval_deadline: "2020-01-01" }));
    expect(await screen.findByRole("button", { name: "Onayla" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Revizyon iste" })).toBeInTheDocument();
    expect(screen.getByText("Yanıt verilmezse talep bugün kendiliğinden tamamlanır.")).toBeInTheDocument();
    cleanup();
    open("admin", delivered({ can_handle: true }));
    expect(await screen.findByText("Düzeltildi.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Onayla" })).toBeNull();
  });

  it("counts the days left until auto-approval from today", async () => {
    const inDays = (n: number) =>
      todayIso()
        .slice(0, 10)
        .replace(/^.*$/, (d) => {
          const x = new Date(`${d}T12:00:00`);
          x.setDate(x.getDate() + n);
          return `${x.getFullYear()}-${String(x.getMonth() + 1).padStart(2, "0")}-${String(x.getDate()).padStart(2, "0")}`;
        });
    open("client", delivered({ requester_side: true, approval_deadline: inDays(3) }));
    expect(await screen.findByText("3 gün içinde yanıt verilmezse talep kendiliğinden tamamlanır.")).toBeInTheDocument();
  });

  it("approve posts and revise needs a reason", async () => {
    const calls = open("client", delivered({ requester_side: true }), {
      "POST /api/requests/r1/approve": delivered(),
    });
    fireEvent.click(await screen.findByRole("button", { name: "Onayla" }));
    await waitFor(() => expect(calls.some((c) => c.path === "/api/requests/r1/approve")).toBe(true));
    fireEvent.click(screen.getByRole("button", { name: "Revizyon iste" }));
    const buttons = await screen.findAllByRole("button", {
      name: "Revizyon iste",
    });
    fireEvent.click(buttons[buttons.length - 1]);
    expect(await screen.findByRole("status")).toHaveTextContent("Neyin değişmesi gerektiğini yazın");
    expect(calls.filter((c) => c.path === "/api/requests/r1/revise")).toHaveLength(0);
  });

  it("handler changes status and assignee", async () => {
    const calls = open("admin", detail({ can_handle: true, status: "new" }), {
      "POST /api/requests/r1/status": detail(),
      "POST /api/requests/r1/assign": detail(),
    });
    fireEvent.click(await screen.findByRole("button", { name: /Durum/ }));
    fireEvent.click(screen.getByRole("option", { name: "Çalışılıyor" }));
    await waitFor(() => expect(calls.find((c) => c.path === "/api/requests/r1/status")?.body).toMatchObject({ status: "working" }));
    fireEvent.click(screen.getByRole("button", { name: /Atanan/ }));
    fireEvent.click(await screen.findByRole("option", { name: "Deniz" }));
    await waitFor(() => expect(calls.find((c) => c.path === "/api/requests/r1/assign")?.body).toMatchObject({ assignee_id: "a2" }));
  });

  it("hands a dev request over to a partner", async () => {
    const calls = open("admin", detail({ can_handle: true }), {
      "POST /api/requests/r1/handover": detail(),
    });
    fireEvent.click(await screen.findByRole("button", { name: "Ortağa devret" }));
    fireEvent.click(await screen.findByLabelText("Mert Kaya"));
    fireEvent.click(screen.getByRole("button", { name: "Devret" }));
    await waitFor(() => expect(calls.find((c) => c.path === "/api/requests/r1/handover")?.body).toMatchObject({ partner_id: "p1" }));
  });

  it("a closed request has no compose", async () => {
    open("client", detail({ status: "done", requester_side: true }));
    expect(await screen.findByText("Bu talep kapandı. Yeni bir konu için yeni talep açabilirsiniz.")).toBeInTheDocument();
    expect(screen.queryByPlaceholderText("Bir yanıt yazın…")).toBeNull();
    expect(screen.queryByRole("button", { name: "Talebi geri çek" })).toBeNull();
  });

  it("sends a message from the compose box", async () => {
    const calls = open("client", detail({ requester_side: true }), {
      "POST /api/requests/r1/messages": detail(),
    });
    fireEvent.change(await screen.findByPlaceholderText("Bir yanıt yazın…"), {
      target: { value: "Hâlâ aynı." },
    });
    fireEvent.click(screen.getByRole("button", { name: "Gönder" }));
    await waitFor(() =>
      expect(calls.find((c) => c.path === "/api/requests/r1/messages")?.body).toMatchObject({ body: "Hâlâ aynı.", file_ids: [] }),
    );
    expect(screen.getByRole("button", { name: "Talebi geri çek" })).toBeInTheDocument();
  });
});
