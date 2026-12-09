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
