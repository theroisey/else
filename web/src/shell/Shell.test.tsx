import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { meAs, mockApi, renderAt } from "../test-utils";
import { Shell } from "./Shell";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const rem = (id: string, owner: string, fired: boolean) => ({
  id,
  text: "x",
  at: "2026-12-09T07:00:00Z",
  owner_id: owner,
  owner_name: "Ayşe Demir",
  client_id: null,
  client_name: null,
  fired,
  done: false,
});

describe("Shell", () => {
  it("counts the user's fired reminders on Görevler", async () => {
    mockApi({
      "GET /api/requests?filter=open": { rows: [], counts: {} },
      "GET /api/reminders": { items: [rem("h1", "me", true), rem("h2", "me", false), rem("h3", "other", true)] },
    });
    renderAt(
      "/tasks",
      "/tasks",
      <Shell me={meAs("partner")} page="tasks">
        <p>body</p>
      </Shell>,
    );
    const nav = await screen.findAllByRole("button", { name: /Görevler\s*1/ });
    expect(nav.length).toBeGreaterThan(0);
  });

  it("asks clients for no reminders", async () => {
    const calls = mockApi({ "GET /api/requests?filter=open": { rows: [], counts: {} } });
    renderAt(
      "/",
      "/",
      <Shell me={meAs("client")} page="today">
        <p>body</p>
      </Shell>,
    );
    await screen.findByText("body");
    expect(calls.some((c) => c.path.startsWith("/api/reminders"))).toBe(false);
  });
});

describe("Search", () => {
  const hits = [
    { kind: "client", id: "A", title: "Alfa Kozmetik", sub: "Müşteri" },
    { kind: "request", id: "r1", title: "Sepet hatası", sub: "#1004 · Alfa Kozmetik · new" },
    { kind: "task", id: "t1", title: "Rapor", sub: "Ayşe Demir" },
  ];
  const setup = () => {
    const calls = mockApi({
      "GET /api/requests?filter=open": { rows: [], counts: {} },
      "GET /api/reminders": { items: [] },
      "GET /api/search?q=alfa": hits,
      "GET /api/search?q=zzz": [],
    });
    renderAt(
      "/",
      "/",
      <Shell me={meAs("admin")} page="today">
        <p>body</p>
      </Shell>,
    );
    return calls;
  };

  it("opens with the button, searches and opens a client", async () => {
    const calls = setup();
    fireEvent.click(screen.getByRole("button", { name: "Ara" }));
    const input = await screen.findByPlaceholderText("Unvan, talep numarası ya da görev");
    fireEvent.change(input, { target: { value: "alfa" } });
    expect(await screen.findByText("Sepet hatası")).toBeInTheDocument();
    expect(screen.getByText("#1004 · Alfa Kozmetik · Yeni")).toBeInTheDocument();
    expect(calls.filter((c) => c.path.startsWith("/api/search")).length).toBe(1);
    fireEvent.click(screen.getByText("Alfa Kozmetik"));
    expect(await screen.findByText("elsewhere")).toBeInTheDocument();
  });

  it("opens with Ctrl+K and shows no results", async () => {
    setup();
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    const input = await screen.findByPlaceholderText("Unvan, talep numarası ya da görev");
    fireEvent.change(input, { target: { value: "zzz" } });
    expect(await screen.findByText("Sonuç yok.")).toBeInTheDocument();
  });
});

describe("Notifications", () => {
  const note = (id: string, kind: string, read: boolean, created_at: string) => ({
    id,
    kind,
    request_id: `r-${id}`,
    request_number: 1004,
    request_title: "Sepet hatası",
    read,
    created_at,
  });
  const setup = (items: ReturnType<typeof note>[], unread: number) => {
    mockApi({
      "GET /api/requests?filter=open": { rows: [], counts: {} },
      "GET /api/reminders": { items: [] },
      "GET /api/notifications": { unread, items },
    });
    renderAt(
      "/",
      "/",
      <Shell me={meAs("admin")} page="today">
        <p>body</p>
      </Shell>,
    );
  };

  it("opens from the bell, shows rows and opens the request", async () => {
    const yesterday = new Date(Date.now() - 864e5).toISOString();
    setup([note("n1", "message", false, yesterday), note("n2", "delivered", true, yesterday)], 1);
    const bell = screen.getByRole("button", { name: "Bildirimler" });
    expect(await screen.findByTestId("bell-dot")).toBeInTheDocument();
    fireEvent.click(bell);
    expect(bell).toHaveAttribute("aria-expanded", "true");
    expect(await screen.findByText("Yeni mesaj")).toBeInTheDocument();
    expect(screen.getByText("Teslim edildi")).toBeInTheDocument();
    expect(screen.getAllByText("#1004 · Sepet hatası")).toHaveLength(2);
    expect(screen.getAllByText("dün")).toHaveLength(2);
    fireEvent.click(screen.getByText("Yeni mesaj"));
    expect(await screen.findByText("elsewhere")).toBeInTheDocument();
  });

  it("shows an empty state without a dot, and closes on Escape", async () => {
    setup([], 0);
    const bell = screen.getByRole("button", { name: "Bildirimler" });
    fireEvent.click(bell);
    expect(await screen.findByText("Bildirim yok.")).toBeInTheDocument();
    expect(screen.queryByTestId("bell-dot")).toBeNull();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByText("Bildirim yok.")).toBeNull();
  });
});
