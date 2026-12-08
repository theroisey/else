import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter, Route, Routes } from "react-router";
import type { Me } from "../api/client";
import { ToastProvider } from "../ui/Toast";
import { Settings } from "./Settings";

const me: Me = {
  id: "u1",
  name: "Ayşe Demir",
  email: "a@x.test",
  role: "admin",
  client_id: null,
  client_name: null,
  locale: "tr",
  theme: "light",
  csrf: "c",
  view_as: null,
};

function setup(status: number) {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response(JSON.stringify({ error: "x" }), { status })),
  );
  const qc = new QueryClient();
  qc.setQueryData(["me"], me);
  render(
    <QueryClientProvider client={qc}>
      <ToastProvider>
        <MemoryRouter initialEntries={["/settings"]}>
          <Routes>
            <Route path="/settings" element={<Settings me={me} />} />
            <Route path="/login" element={<p>login page</p>} />
          </Routes>
        </MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
  );
  return qc;
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("Settings", () => {
  it("logout still signs out locally when the session is already gone", async () => {
    const qc = setup(401);
    fireEvent.click(screen.getByRole("button", { name: "Çıkış yap" }));
    expect(await screen.findByText("login page")).toBeInTheDocument();
    expect(qc.getQueryData(["me"])).toBeNull();
  });

  it("a failed theme save rolls back and tells the user", async () => {
    setup(500);
    document.documentElement.dataset.theme = "light";
    fireEvent.click(screen.getByRole("radio", { name: "Koyu" }));
    await waitFor(() => expect(screen.getByRole("radio", { name: "Açık" })).toBeChecked());
    expect(document.documentElement.dataset.theme).toBe("light");
    expect(screen.getByRole("status")).toHaveTextContent("Kaydedilemedi");
  });
});
