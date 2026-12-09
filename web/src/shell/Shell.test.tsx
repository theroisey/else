import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, screen } from "@testing-library/react";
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
