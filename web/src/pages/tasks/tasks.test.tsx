import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { meAs, mockApi, renderAt } from "../../test-utils";
import type { Task } from "../../api/work";
import { TasksPage } from "./TasksPage";
import { NewTaskDialog } from "./NewTaskDialog";
import { NewRecurringDialog } from "./NewRecurringDialog";
import { ruleLabel } from "./rule";
import { ClientTasksTab } from "./ClientTasksTab";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const task = (over: Partial<Task> = {}): Task => ({
  id: "t1",
  title: "Rapor hazırla",
  client_id: "A",
  client_name: "Alfa Kozmetik",
  assignee_id: "me",
  assignee_name: "Ayşe Demir",
  due_date: "2099-01-01",
  group: "Alfa · reklam",
  done: false,
  request_id: null,
  request_number: null,
  ...over,
});

describe("ruleLabel", () => {
  it("uses the demo's wording", () => {
    expect(ruleLabel({ freq: "weekly", interval: 1, weekday: 1, monthday: null })).toBe("Her pazartesi");
    expect(ruleLabel({ freq: "weekly", interval: 2, weekday: 7, monthday: null })).toBe("2 haftada bir pazar");
    expect(ruleLabel({ freq: "monthly", interval: 1, weekday: null, monthday: 1 })).toBe("Her ayın 1’i");
    expect(ruleLabel({ freq: "monthly", interval: 3, weekday: null, monthday: 26 })).toBe("3 ayda bir, ayın 26’sı");
    expect(ruleLabel({ freq: "daily", interval: 1, weekday: null, monthday: null })).toBe("Her gün");
    expect(ruleLabel({ freq: "daily", interval: 2, weekday: null, monthday: null })).toBe("Her 2 günde bir");
  });
});

describe("TasksPage", () => {
  it("groups tasks and toggles one", async () => {
    const calls = mockApi({
      "GET /api/tasks": {
        items: [
          task(),
          task({ id: "t2", title: "Görseller", group: "Alfa · reklam", done: true }),
          task({
            id: "t3",
            title: "Yedek teklifleri",
            group: "İç işler",
            client_id: null,
            client_name: null,
            request_id: "r1",
            request_number: 1004,
          }),
        ],
      },
      "POST /api/tasks/t1/done": task({ done: true }),
    });
    renderAt("/tasks", "/tasks", <TasksPage me={meAs("admin")} />);
    expect(await screen.findByText("Rapor hazırla")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Alfa · reklam 1 açık" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "İç işler 1 açık" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "#1004" })).toBeInTheDocument();
    expect(screen.getByText("Tüm görevler, proje gruplarına göre.")).toBeInTheDocument();
    fireEvent.click(screen.getAllByRole("checkbox", { name: "Tamamlandı" })[0]);
    await waitFor(() => expect(calls.find((c) => c.path === "/api/tasks/t1/done")?.body).toMatchObject({ done: true }));
  });

  it("opens the reminders tab from ?t=rem", async () => {
    mockApi({
      "GET /api/reminders": {
        items: [
          {
            id: "h1",
            text: "Sözleşme görüşmesi",
            at: "2099-12-15T07:00:00Z",
            owner_id: "me",
            owner_name: "Ayşe Demir",
            client_id: null,
            client_name: null,
            fired: false,
            done: false,
          },
        ],
      },
    });
    renderAt("/tasks?t=rem", "/tasks", <TasksPage me={meAs("partner")} />);
    expect(await screen.findByText("Sözleşme görüşmesi")).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Hatırlatıcılar" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("button", { name: /Hatırlatıcı/ })).toBeInTheDocument();
    expect(screen.getByText("Size atanan ve müşterilerinizle ilgili görevler.")).toBeInTheDocument();
  });

  it("lists recurring rules with their labels", async () => {
    mockApi({
      "GET /api/recurring": {
        items: [
          {
            id: "g1",
            title: "Aylık reklam raporu",
            assignee_id: "me",
            assignee_name: "Ayşe Demir",
            client_id: null,
            client_name: null,
            freq: "monthly",
            interval: 1,
            weekday: null,
            monthday: 1,
            next_date: "2027-01-01",
            active: true,
          },
        ],
      },
    });
    renderAt("/tasks?t=rec", "/tasks", <TasksPage me={meAs("admin")} />);
    const table = within(await screen.findByRole("table"));
    expect(table.getByText("Her ayın 1’i")).toBeInTheDocument();
    expect(table.getByRole("button", { name: "Durdur" })).toBeInTheDocument();
  });
});

describe("TaskRows", () => {
  it("lets a partner tick only their own tasks", async () => {
    mockApi({
      "GET /api/tasks": { items: [task(), task({ id: "t2", title: "Yöneticinin işi", assignee_id: "a1", assignee_name: "Ezgi" })] },
    });
    renderAt("/tasks", "/tasks", <TasksPage me={meAs("partner")} />);
    await screen.findByText("Yöneticinin işi");
    expect(screen.getAllByRole("checkbox", { name: "Tamamlandı" }).map((c) => (c as HTMLInputElement).disabled)).toEqual([false, true]);
  });
});

describe("ReminderRows and view-as", () => {
  const rem = {
    id: "h1",
    text: "Ara",
    at: "2026-12-15T07:00:00Z",
    owner_id: "me",
    owner_name: "Ayşe Demir",
    client_id: null,
    client_name: null,
    fired: false,
    done: false,
  };
  it("shows reminder times in APP_TIMEZONE", async () => {
    mockApi({ "GET /api/reminders": { items: [rem] } });
    renderAt("/tasks?t=rem", "/tasks", <TasksPage me={meAs("admin", { timezone: "Europe/Istanbul" })} />);
    expect(await screen.findByText("15 Ara 2026 10:00")).toBeInTheDocument();
    cleanup();
    mockApi({ "GET /api/reminders": { items: [rem] } });
    renderAt("/tasks?t=rem", "/tasks", <TasksPage me={meAs("admin", { timezone: "America/New_York" })} />);
    expect(await screen.findByText("15 Ara 2026 02:00")).toBeInTheDocument();
  });

  it("hides the add buttons in view-as", async () => {
    mockApi({ "GET /api/tasks": { items: [] }, "GET /api/tasks?client_id=A": { items: [] } });
    const viewAs = { id: "p1", name: "Can", role: "partner" as const, client_id: null, client_name: null };
    renderAt("/tasks", "/tasks", <TasksPage me={meAs("admin", { view_as: viewAs })} />);
    await screen.findByText("Görev bulunmuyor.");
    expect(screen.queryByRole("button", { name: /Yeni görev/ })).toBeNull();
    cleanup();
    renderAt("/", "/", <ClientTasksTab me={meAs("admin", { view_as: viewAs })} clientId="A" />);
    await screen.findByText("Görev bulunmuyor.");
    expect(screen.queryByRole("button", { name: /Görev ekle/ })).toBeNull();
  });
});

describe("dialogs", () => {
  it("partner sees only themself as assignee", async () => {
    mockApi({ "GET /api/tasks/assignees": [{ id: "me", name: "Ayşe Demir" }], "GET /api/clients": [], "GET /api/tasks": { items: [] } });
    renderAt("/", "/", <NewTaskDialog open me={meAs("partner")} onClose={() => {}} />);
    const kime = await screen.findByLabelText("Kime");
    await waitFor(() => expect(within(kime.closest(".fld") as HTMLElement).getByText("Ayşe Demir")).toBeInTheDocument());
  });

  it("recurring dialog sends the monthly rule", async () => {
    const calls = mockApi({
      "GET /api/tasks/assignees": [{ id: "me", name: "Ayşe Demir" }],
      "GET /api/clients": [],
      "POST /api/recurring": { id: "g1" },
    });
    renderAt("/", "/", <NewRecurringDialog open me={meAs("admin")} onClose={() => {}} />);
    fireEvent.change(await screen.findByLabelText("Görev"), { target: { value: "Aylık rapor" } });
    fireEvent.click(screen.getByRole("radio", { name: "Her ay" }));
    fireEvent.change(screen.getByLabelText("Ayın günü"), { target: { value: "31" } });
    await waitFor(() => expect(screen.getByRole("button", { name: "Ekle" })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: "Ekle" }));
    await waitFor(() =>
      expect(calls.find((c) => c.method === "POST")?.body).toMatchObject({
        title: "Aylık rapor",
        freq: "monthly",
        interval: 1,
        monthday: 31,
        weekday: null,
      }),
    );
  });
});

describe("ClientTasksTab", () => {
  it("lists only the client's tasks", async () => {
    mockApi({ "GET /api/tasks?client_id=A": { items: [task()] } });
    renderAt("/", "/", <ClientTasksTab me={meAs("admin")} clientId="A" />);
    expect(await screen.findByText("Rapor hazırla")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Görev ekle/ })).toBeInTheDocument();
  });
});

describe("work errors", () => {
  it("have Turkish texts", async () => {
    const { errorText } = await import("../../i18n");
    for (const code of ["client_invalid", "date_invalid", "at_invalid", "rule_invalid"]) {
      expect(errorText(code)).not.toBe(errorText("internal"));
    }
  });
});

describe("ruleLabel per locale", () => {
  it("writes weekdays and ordinals in fr, en and de", async () => {
    const { setLocale } = await import("../../i18n");
    const weekly = { freq: "weekly" as const, interval: 1, weekday: 1, monthday: null };
    const monthly = { freq: "monthly" as const, interval: 1, weekday: null, monthday: 1 };
    try {
      setLocale("fr");
      expect(ruleLabel(weekly)).toBe("Chaque lundi");
      expect(ruleLabel(monthly)).toBe("Chaque mois le 1er");
      expect(ruleLabel({ ...monthly, interval: 3, monthday: 26 })).toBe("Tous les 3 mois le 26");
      setLocale("en");
      expect(ruleLabel({ ...weekly, interval: 2, weekday: 7 })).toBe("Every 2 weeks on Sunday");
      expect(ruleLabel({ ...monthly, monthday: 22 })).toBe("Monthly on the 22nd");
      expect(ruleLabel({ ...monthly, monthday: 12 })).toBe("Monthly on the 12th");
      setLocale("de");
      expect(ruleLabel(weekly)).toBe("Jeden Montag");
      expect(ruleLabel({ freq: "daily", interval: 2, weekday: null, monthday: null })).toBe("Alle 2 Tage");
    } finally {
      setLocale("tr");
    }
  });
});
