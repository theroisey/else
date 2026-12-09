import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { meAs, mockApi, renderAt } from "../../test-utils";
import { FilesTable } from "./FilesTable";
import { ClientPage } from "../clients/ClientPage";
import { Settings } from "../Settings";
import { RequestTable } from "../requests/RequestsPage";

const push = vi.hoisted(() => ({
  enablePush: vi.fn(async () => true),
  disablePush: vi.fn(async () => {}),
  pushState: vi.fn(async () => false),
  pushSupported: vi.fn(() => true),
}));
vi.mock("../../push", () => push);

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

const file = {
  id: "f1",
  name: "ekran.png",
  mime: "image/png",
  size: 2048,
  request_id: "r1",
  request_number: 1004,
  uploaded_by_name: "Ceren Aksoy",
  created_at: "2026-12-01T09:00:00Z",
};

describe("FilesTable", () => {
  it("lists a file with its request and uploader", async () => {
    mockApi({ "GET /api/files?client_id=A": [file] });
    renderAt("/", "/", <FilesTable clientId="A" />);
    expect(await screen.findByText("ekran.png")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "#1004" })).toBeInTheDocument();
    expect(screen.getByText("Ceren Aksoy")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /ekran\.png/ })).toHaveAttribute("href", "/api/files/f1");
    fireEvent.click(screen.getByRole("button", { name: "#1004" }));
    expect(await screen.findByText("elsewhere")).toBeInTheDocument();
  });

  it("has an empty state", async () => {
    mockApi({ "GET /api/files?client_id=A": [] });
    renderAt("/", "/", <FilesTable clientId="A" />);
    expect(await screen.findByText("Dosya bulunmuyor.")).toBeInTheDocument();
  });
});

describe("ClientPage", () => {
  it("shows files and requests tabs", async () => {
    mockApi({
      "GET /api/clients/A": {
        id: "A",
        name: "Alfa Kozmetik",
        archived: false,
        open: [],
        overdue: [],
        open_requests: 1,
      },
      "GET /api/services?client_id=A": [],
      "GET /api/charges?client_id=A": { rows: [], remaining: [] },
      "GET /api/files?client_id=A": [file],
      "GET /api/requests?filter=all": {
        rows: [
          {
            id: "r1",
            number: 1004,
            title: "Sepet hatası",
            type: "bug",
            priority: "normal",
            client_id: "A",
            client_name: "Alfa",
            target: "dev",
            partner_id: null,
            partner_name: null,
            assignee_id: null,
            assignee_name: null,
            status: "new",
            last_at: "2026-12-01T09:00:00Z",
            unread: 0,
          },
        ],
        counts: {},
      },
    });
    renderAt("/clients/A", "/clients/:id", <ClientPage me={meAs("admin")} />);
    expect(await screen.findByText("Sepet hatası")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "Dosyalar" }));
    expect(await screen.findByText("ekran.png")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "Talepler" }));
    expect(await screen.findByRole("button", { name: "Talep aç" })).toBeInTheDocument();
  });
});

describe("RequestTable", () => {
  it("marks unread rows", () => {
    renderAt(
      "/",
      "/",
      <RequestTable
        list={[
          {
            id: "r1",
            number: 1,
            title: "T",
            type: "bug",
            priority: "normal",
            client_id: "A",
            client_name: "Alfa",
            target: "dev",
            partner_id: null,
            partner_name: null,
            assignee_id: null,
            assignee_name: null,
            status: "new",
            last_at: "2026-12-01T09:00:00Z",
            unread: 2,
          },
        ]}
      />,
    );
    expect(screen.getByLabelText("Okunmamış")).toBeInTheDocument();
  });
});

describe("Settings", () => {
  it("lets admins change the auto-approval window", async () => {
    const calls = mockApi({
      "GET /api/settings": { auto_approve_days: 7 },
      "PATCH /api/settings": { auto_approve_days: 10 },
    });
    renderAt("/settings", "/settings", <Settings me={meAs("admin")} />);
    const field = await screen.findByLabelText("Otomatik onay süresi (gün)");
    await waitFor(() => expect(field).toHaveValue("7"));
    fireEvent.change(field, { target: { value: "10" } });
    // The Profil card has its own Kaydet: use the one in the Talepler card.
    fireEvent.click(within(field.closest("section") as HTMLElement).getByRole("button", { name: "Kaydet" }));
    await waitFor(() =>
      expect(calls.find((c) => c.method === "PATCH")?.body).toMatchObject({
        auto_approve_days: 10,
      }),
    );
    expect(screen.getByText("Yalnızca giriş kodu gönderilir. Başka e-posta gitmez.")).toBeInTheDocument();
  });

  it("drops this device's push subscription on logout", async () => {
    mockApi({ "POST /api/auth/logout": {} });
    renderAt("/settings", "/settings", <Settings me={meAs("client")} />);
    fireEvent.click(await screen.findByRole("button", { name: "Çıkış yap" }));
    await waitFor(() => expect(push.disablePush).toHaveBeenCalled());
  });

  it("hides the field from others and turns push on", async () => {
    mockApi({});
    renderAt("/settings", "/settings", <Settings me={meAs("client")} />);
    const sw = await screen.findByRole("checkbox", {
      name: "Telefona bildirim",
    });
    expect(screen.queryByLabelText("Otomatik onay süresi (gün)")).toBeNull();
    fireEvent.click(sw);
    await waitFor(() => expect(push.enablePush).toHaveBeenCalled());
    expect(await screen.findByRole("status")).toHaveTextContent("Bu cihazda bildirimler açıldı");
  });
});
