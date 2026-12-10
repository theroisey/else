import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { meAs, mockApi, renderAt } from "../../test-utils";
import { UsersPage } from "./UsersPage";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const u = (id: string, name: string, role: string, status = "active", client: [string, string] | null = null) => ({
  id,
  name,
  email: `${id}@x.test`,
  role,
  client_id: client?.[0] ?? null,
  client_name: client?.[1] ?? null,
  status,
  created_at: "2026-12-01T00:00:00Z",
});
const users = [
  u("me", "Ayşe Demir", "admin"),
  u("p1", "Can Ortak", "partner"),
  u("p2", "Ece Ortak", "partner", "invited"),
  u("c1", "Deniz Müşteri", "client", "disabled", ["A", "Alfa Kozmetik"]),
];
const api = (extra = {}) =>
  mockApi({
    "GET /api/users": users,
    "GET /api/clients": [{ id: "A", name: "Alfa Kozmetik", archived: false }],
    ...extra,
  });

describe("Users", () => {
  it("lists three cards with counts and badges", async () => {
    api();
    renderAt("/users", "/users", <UsersPage me={meAs("admin")} />);
    expect(await screen.findByRole("heading", { name: /Yöneticiler\s*1/ })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: /Ortaklar\s*2/ })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: /Müşteri kullanıcıları\s*1/ })).toBeInTheDocument();
    expect(screen.getByText("Davet edildi")).toBeInTheDocument();
    expect(screen.getByText("Kapalı")).toBeInTheDocument();
    const admins = screen.getByText("Ayşe Demir").closest("tr") as HTMLElement;
    expect(within(admins).queryByRole("button", { name: "Gözünden gör" })).not.toBeInTheDocument();
  });

  it("starts view-as and goes to Today", async () => {
    const calls = api({ "POST /api/view-as": {} });
    renderAt("/users", "/users", <UsersPage me={meAs("admin")} />);
    const row = (await screen.findByText("Can Ortak")).closest("tr") as HTMLElement;
    fireEvent.click(within(row).getByRole("button", { name: "Gözünden gör" }));
    await waitFor(() => expect(calls.find((c) => c.path === "/api/view-as")?.body).toEqual({ user_id: "p1" }));
    expect(await screen.findByText("elsewhere")).toBeInTheDocument();
  });

  it("disables and enables a user", async () => {
    const calls = api({ "PATCH /api/users/p1": users[1], "PATCH /api/users/c1": users[3] });
    renderAt("/users", "/users", <UsersPage me={meAs("admin")} />);
    const row = (await screen.findByText("Can Ortak")).closest("tr") as HTMLElement;
    fireEvent.click(within(row).getByRole("button", { name: "Kapat" }));
    const closed = screen.getByText("Deniz Müşteri").closest("tr") as HTMLElement;
    fireEvent.click(within(closed).getByRole("button", { name: "Aç" }));
    await waitFor(() =>
      expect(calls.filter((c) => c.method === "PATCH").map((c) => [c.path, (c.body as { status: string }).status])).toEqual([
        ["/api/users/p1", "disabled"],
        ["/api/users/c1", "active"],
      ]),
    );
  });

  it("invites a client user with the client", async () => {
    const calls = api({ "POST /api/users": u("n1", "Yeni Kişi", "client", "invited", ["A", "Alfa Kozmetik"]) });
    renderAt("/users", "/users", <UsersPage me={meAs("admin")} />);
    fireEvent.click(await screen.findByRole("button", { name: "Davet et" }));
    // The closed email dialog has an "E-posta" field too: ask the invite dialog.
    const invite = within(screen.getByRole("dialog", { name: "Kullanıcı davet et" }));
    fireEvent.change(invite.getByLabelText("Ad soyad"), { target: { value: "Yeni Kişi" } });
    fireEvent.change(invite.getByLabelText("E-posta"), { target: { value: "yeni@x.test" } });
    expect(invite.getByText("Kişi bu adrese gelen kodla giriş yapar.")).toBeInTheDocument();
    await invite.findByText("Yalnızca müşteri rolü için.");
    fireEvent.click(screen.getByRole("button", { name: "Davet gönder" }));
    await waitFor(() =>
      expect(calls.find((c) => c.method === "POST")?.body).toMatchObject({
        name: "Yeni Kişi",
        email: "yeni@x.test",
        role: "client",
        client_id: "A",
      }),
    );
    // One badge (Ece) plus the toast.
    await waitFor(() => expect(screen.getAllByText("Davet edildi").length).toBe(2));
  });

  it("sets the real email of an invited user only", async () => {
    const calls = api({ "PATCH /api/users/p2": { ...users[2], email: "ece@real.test" } });
    renderAt("/users", "/users", <UsersPage me={meAs("admin")} />);
    const active = (await screen.findByText("Can Ortak")).closest("tr") as HTMLElement;
    expect(within(active).queryByRole("button", { name: "E-postayı değiştir" })).not.toBeInTheDocument();
    const invited = screen.getByText("Ece Ortak").closest("tr") as HTMLElement;
    fireEvent.click(within(invited).getByRole("button", { name: "E-postayı değiştir" }));
    // The invite dialog's closed form has an E-posta field too; the open one holds the current address.
    const field = await screen.findByDisplayValue("p2@x.test");
    expect(field).toHaveAccessibleName("E-posta");
    fireEvent.change(field, { target: { value: "ece@real.test" } });
    fireEvent.click(screen.getByRole("button", { name: "Kaydet" }));
    await waitFor(() => expect(calls.find((c) => c.method === "PATCH")?.body).toMatchObject({ email: "ece@real.test" }));
    expect((calls.find((c) => c.method === "PATCH")?.body as { request_id?: string }).request_id).toBeTruthy();
    expect(await screen.findByText("E-posta kaydedildi")).toBeInTheDocument();
  });

  it("shows no actions in view-as", async () => {
    api();
    renderAt(
      "/users",
      "/users",
      <UsersPage me={meAs("admin", { view_as: { id: "x", name: "X", role: "admin", client_id: null, client_name: null } })} />,
    );
    await screen.findByText("Can Ortak");
    expect(screen.queryByRole("button", { name: "Gözünden gör" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Davet et" })).not.toBeInTheDocument();
  });
});

describe("Client users tab", () => {
  it("lists the client's users and invites to it", async () => {
    const { ClientUsersTab } = await import("./ClientUsersTab");
    api();
    renderAt("/clients/A", "/clients/:id", <ClientUsersTab me={meAs("admin")} clientId="A" />);
    expect(await screen.findByText("Panele giriş yapabilenler")).toBeInTheDocument();
    expect(await screen.findByText("Deniz Müşteri")).toBeInTheDocument();
    expect(screen.queryByText("Can Ortak")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Davet et" }));
    expect(await screen.findByText("Kullanıcı davet et")).toBeInTheDocument();
  });
});

describe("Users in English", () => {
  it("renders cards and actions in en", async () => {
    const { setLocale } = await import("../../i18n");
    setLocale("en");
    try {
      api();
      renderAt("/users", "/users", <UsersPage me={meAs("admin")} />);
      expect(await screen.findByRole("heading", { name: /Admins\s*1/ })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Invite" })).toBeInTheDocument();
      expect(screen.getAllByRole("button", { name: "View as" }).length).toBeGreaterThan(0);
    } finally {
      setLocale("tr");
    }
  });
});
