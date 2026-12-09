import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { meAs, mockApi, renderAt } from "../../test-utils";
import type { AuditRow } from "../../api/surfaces";
import { ACTIONS } from "./labels";
import { AuditPage } from "./AuditPage";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

/** Every action string the server writes (grep of src/ for audit::record calls). */
const SERVER_ACTIONS = [
  "auth.login",
  "auth.logout",
  "charge.cancelled",
  "charge.created",
  "charge.generated",
  "client.archived",
  "client.created",
  "client.restored",
  "client.updated",
  "expense.created",
  "expense.paid",
  "file.uploaded",
  "me.updated",
  "partner_move.created",
  "payment.created",
  "push.subscribed",
  "push.unsubscribed",
  "recurring.created",
  "recurring.paused",
  "recurring.resumed",
  "refund.created",
  "reminder.created",
  "reminder.done",
  "reminder.fired",
  "request.approve",
  "request.assign",
  "request.auto_approved",
  "request.cancel",
  "request.created",
  "request.deliver",
  "request.handover",
  "request.messages",
  "request.revise",
  "request.status",
  "service.created",
  "service.ended",
  "service.paused",
  "service.price_changed",
  "service.resumed",
  "settings.updated",
  "task.auto_done",
  "task.created",
  "task.done",
  "task.generated",
  "task.linked",
  "task.reopened",
  "user.activated",
  "user.disabled",
  "user.invited",
  "user.updated",
  "view_as.started",
  "view_as.stopped",
];

const row = (id: number, extra: Partial<AuditRow>): AuditRow => ({
  id,
  at: "2026-12-09T07:05:00Z",
  actor_id: "u1",
  actor_name: "Ayşe Demir",
  view_as_name: null,
  action: "request.created",
  entity: "request",
  entity_id: "r1",
  subject: "#1004",
  client_id: "A",
  client_name: "Alfa",
  ...extra,
});

describe("Audit", () => {
  it("labels every server action", () => {
    expect(SERVER_ACTIONS.filter((a) => !(a in ACTIONS))).toEqual([]);
  });

  it("renders rows, the system actor and pages", async () => {
    const calls = mockApi({
      "GET /api/audit": {
        items: [
          row(3, {}),
          row(2, { actor_id: null, actor_name: null, action: "charge.generated", entity: "charge", subject: "Bakım · 2026-12" }),
          row(1, {
            action: "view_as.started",
            entity: "user",
            subject: "Can Ortak",
            client_id: null,
            client_name: null,
            view_as_name: "Can Ortak",
          }),
        ],
        next: 1,
      },
      "GET /api/audit?before=1": { items: [row(0, { action: "made.up", subject: null, client_name: null })], next: null },
    });
    renderAt("/audit", "/audit", <AuditPage me={meAs("admin", { timezone: "Europe/Istanbul" })} />);
    expect(await screen.findByText("Talep açıldı · #1004 · Alfa")).toBeInTheDocument();
    expect(screen.getAllByText("9 Ara 2026 10:05").length).toBeGreaterThan(0);
    expect(screen.getByText("Sistem")).toBeInTheDocument();
    expect(screen.getByText("Borç oluşturuldu · Bakım · 2026-12 · Alfa")).toBeInTheDocument();
    expect(screen.getByText("Ayşe Demir (Can Ortak olarak)")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Daha fazla" }));
    expect(await screen.findByText("made.up")).toBeInTheDocument();
    expect(calls.map((c) => c.path)).toContain("/api/audit?before=1");
    expect(screen.queryByRole("button", { name: "Daha fazla" })).not.toBeInTheDocument();
  });
});
