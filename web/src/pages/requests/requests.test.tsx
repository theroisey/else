import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { meAs, mockApi, renderAt } from "../../test-utils";
import { RequestsPage } from "./RequestsPage";
import { NewRequestDialog } from "./NewRequestDialog";
import type { RequestRow } from "../../api/requests";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const row = (over: Partial<RequestRow> = {}): RequestRow => ({
  id: "r1",
  number: 1004,
  title: "Sepet açılmıyor",
  type: "bug",
  priority: "urgent",
  client_id: "A",
  client_name: "Alfa Kozmetik",
  target: "dev",
  partner_id: null,
  partner_name: null,
  assignee_id: null,
  assignee_name: null,
  status: "new",
  last_at: "2026-12-08T10:00:00.000Z",
  unread: 0,
  ...over,
});
const counts = {
  open: 2,
  approval: 0,
  done: 1,
  all: 3,
  mine: 0,
  dev: 1,
  partner: 1,
  unassigned: 1,
};

describe("RequestsPage", () => {
  it("shows the admin's segments with counts and the demo's row", async () => {
    mockApi({ "GET /api/requests?filter=open": { rows: [row()], counts } });
    renderAt("/requests", "/requests", <RequestsPage me={meAs("admin")} />);
    expect(await screen.findByText("Sepet açılmıyor")).toBeInTheDocument();
    expect(screen.getAllByRole("tab").map((b) => b.textContent)).toEqual([
      "Açık2",
      "Atanmamış1",
      "Yazılım1",
      "Ortaklar1",
      "Tamamlanan1",
      "Tümü3",
    ]);
    expect(screen.getByText(/#1004 · Hata/)).toBeInTheDocument();
    expect(screen.getByText("Acil")).toBeInTheDocument();
    expect(screen.getByText("Atanmadı")).toBeInTheDocument();
    const table = within(screen.getByRole("table"));
    expect(table.getByText("Yazılım ekibi")).toBeInTheDocument();
    expect(table.getByText("Yeni")).toBeInTheDocument();
  });

  it("shows the client's segments and switches the filter", async () => {
    const calls = mockApi({
      "GET /api/requests?filter=open": { rows: [], counts },
      "GET /api/requests?filter=approval": {
        rows: [row({ status: "approval", title: "Onaylanacak" })],
        counts,
      },
    });
    renderAt("/requests", "/requests", <RequestsPage me={meAs("client")} />);
    await waitFor(() =>
      expect(screen.getAllByRole("tab").map((b) => b.textContent)).toEqual(["Açık2", "Onayınızda0", "Tamamlanan1", "Tümü3"]),
    );
    expect(screen.queryByRole("columnheader", { name: "Müşteri" })).toBeNull();
    fireEvent.click(screen.getByRole("tab", { name: /Onayınızda/ }));
    expect(await screen.findByText("Onaylanacak")).toBeInTheDocument();
    expect(calls.some((c) => c.path === "/api/requests?filter=approval")).toBe(true);
  });
});

describe("NewRequestDialog", () => {
  const targets = (list: { id: string; name: string }[]) => ({
    "GET /api/request-targets?client_id=A": list,
  });

  it("hides the client select for clients and lists partner targets", async () => {
    mockApi(targets([{ id: "p1", name: "Mert Kaya" }]));
    renderAt("/", "/", <NewRequestDialog open me={meAs("client")} onClose={() => {}} />);
    const kime = await screen.findByRole("radiogroup", { name: "Kime" });
    await waitFor(() => expect(within(kime).getAllByRole("radio")).toHaveLength(2));
    expect(within(kime).getByLabelText("Yazılım ekibi")).toBeChecked();
    expect(within(kime).getByLabelText("Ortak · Mert Kaya")).toBeInTheDocument();
    expect(screen.queryByText("Müşteri")).toBeNull();
    expect(screen.queryByText("Bu müşterinin ortağı yok.")).toBeNull();
  });

  it("says when the client has no partner", async () => {
    mockApi(targets([]));
    renderAt("/", "/", <NewRequestDialog open me={meAs("client")} onClose={() => {}} />);
    expect(await screen.findByText("Bu müşterinin ortağı yok.")).toBeInTheDocument();
  });

  it("offers a partner only Roisey and no 'no partner' hint", async () => {
    // The server leaves the calling partner out of the targets.
    mockApi({ ...targets([]), "GET /api/clients": [{ id: "A", name: "Alfa Kozmetik", archived: false }] });
    renderAt("/", "/", <NewRequestDialog open me={meAs("partner")} onClose={() => {}} />);
    const kime = await screen.findByRole("radiogroup", { name: "Kime" });
    await waitFor(() => expect(within(kime).getAllByRole("radio")).toHaveLength(1));
    expect(screen.queryByText("Bu müşterinin ortağı yok.")).toBeNull();
  });

  it("uploads, submits and opens the new request", async () => {
    const calls = mockApi({
      ...targets([]),
      "POST /api/files": {
        id: "f1",
        name: "ekran.png",
        mime: "image/png",
        size: 2048,
      },
      "POST /api/requests": { id: "r9", number: 1000 },
    });
    renderAt("/", "/", <NewRequestDialog open me={meAs("client")} onClose={() => {}} />);
    fireEvent.change(await screen.findByLabelText("Başlık"), {
      target: { value: "Sepet hatası" },
    });
    fireEvent.change(screen.getByLabelText("Açıklama"), {
      target: { value: "Ödeme adımında kalıyor." },
    });
    const file = new File(["png"], "ekran.png", { type: "image/png" });
    fireEvent.change(screen.getByLabelText("Dosya ekle"), {
      target: { files: [file] },
    });
    expect(await screen.findByText("ekran.png")).toBeInTheDocument();
    const up = calls.find((c) => c.path === "/api/files")!;
    expect(up.body).toMatchObject({ client_id: "A", file: "ekran.png" });
    expect((up.body as { request_id: string }).request_id).toMatch(/[0-9a-f-]{36}/);
    fireEvent.click(screen.getByRole("button", { name: "Talebi gönder" }));
    expect(await screen.findByText("elsewhere")).toBeInTheDocument();
    const post = calls.find((c) => c.method === "POST" && c.path === "/api/requests")!;
    expect(post.body).toMatchObject({
      client_id: "A",
      target: "dev",
      type: "bug",
      priority: "normal",
      title: "Sepet hatası",
      description: "Ödeme adımında kalıyor.",
      file_ids: ["f1"],
    });
  });

  it("keeps every chip when a second pick starts during an upload", async () => {
    mockApi({
      ...targets([]),
      "POST /api/files": (b: unknown) => {
        const name = (b as { file: string }).file;
        return { status: 200, body: { id: name, name, mime: "image/png", size: 10 } };
      },
    });
    renderAt("/", "/", <NewRequestDialog open me={meAs("client")} onClose={() => {}} />);
    const input = await screen.findByLabelText("Dosya ekle");
    fireEvent.change(input, { target: { files: [new File(["a"], "a.png", { type: "image/png" })] } });
    fireEvent.change(input, { target: { files: [new File(["b"], "b.png", { type: "image/png" })] } });
    expect(await screen.findByText("a.png")).toBeInTheDocument();
    expect(await screen.findByText("b.png")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByText("a.png")).toBeInTheDocument());
  });

  it("refuses a file over 25 MB before any upload", async () => {
    const calls = mockApi(targets([]));
    renderAt("/", "/", <NewRequestDialog open me={meAs("client")} onClose={() => {}} />);
    const big = new File(["x"], "video.mp4", { type: "video/mp4" });
    Object.defineProperty(big, "size", { value: 26 * 1024 * 1024 });
    fireEvent.change(await screen.findByLabelText("Dosya ekle"), {
      target: { files: [big] },
    });
    expect(await screen.findByRole("status")).toHaveTextContent("Dosya 25 MB’tan büyük olamaz");
    expect(calls.filter((c) => c.path === "/api/files")).toHaveLength(0);
  });

  it("lets admins pick the client", async () => {
    mockApi({
      ...targets([]),
      "GET /api/clients": [
        {
          id: "A",
          name: "Alfa Kozmetik",
          archived: false,
          open: [],
          overdue: [],
          open_requests: 0,
        },
      ],
    });
    renderAt("/", "/", <NewRequestDialog open me={meAs("admin")} onClose={() => {}} />);
    expect(await screen.findByText("Müşteri")).toBeInTheDocument();
    expect(await screen.findByText("Bu müşterinin ortağı yok.")).toBeInTheDocument();
  });
});

describe("RequestsPage in French", () => {
  it("renders segments, headers and lead in fr", async () => {
    const { setLocale } = await import("../../i18n");
    setLocale("fr");
    try {
      mockApi({ "GET /api/requests?filter=open": { rows: [row()], counts } });
      renderAt("/requests", "/requests", <RequestsPage me={meAs("admin")} />);
      expect(await screen.findByText("Sepet açılmıyor")).toBeInTheDocument();
      expect(screen.getByRole("heading", { name: "Demandes" })).toBeInTheDocument();
      expect(screen.getByText("Toutes les demandes des clients.")).toBeInTheDocument();
      expect(screen.getAllByRole("tab").map((b) => b.textContent)).toEqual([
        "Ouvertes2",
        "Non assignées1",
        "Logiciel1",
        "Partenaires1",
        "Terminées1",
        "Tout3",
      ]);
      expect(screen.getByRole("button", { name: /Nouvelle demande/ })).toBeInTheDocument();
    } finally {
      setLocale("tr");
    }
  });
});
