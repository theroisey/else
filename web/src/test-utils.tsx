import type { ReactNode } from "react";
import { vi } from "vitest";
import { render } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter, Route, Routes } from "react-router";
import type { Me, Role } from "./api/client";
import { ToastProvider } from "./ui/Toast";

export type Call = { method: string; path: string; body: unknown };
type Handler = unknown | ((body: unknown) => { status: number; body: unknown });

/** Mocks fetch with `"METHOD /path?query"` keys. Unmatched requests answer 404. */
export function mockApi(routes: Record<string, Handler>) {
  const calls: Call[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: string, init?: RequestInit) => {
      const method = init?.method ?? "GET";
      const raw = init?.body;
      // Multipart uploads are recorded as their text fields plus the file's name.
      const body =
        raw instanceof FormData
          ? Object.fromEntries([...raw.entries()].map(([k, v]) => [k, typeof v === "string" ? v : (v as File).name]))
          : raw
            ? JSON.parse(String(raw))
            : undefined;
      calls.push({ method, path: input, body });
      const h = routes[`${method} ${input}`];
      if (h === undefined) return new Response(JSON.stringify({ error: "not_found" }), { status: 404 });
      const out = typeof h === "function" ? (h as (b: unknown) => { status: number; body: unknown })(body) : { status: 200, body: h };
      return new Response(JSON.stringify(out.body), { status: out.status });
    }),
  );
  return calls;
}

export const meAs = (role: Role, extra: Partial<Me> = {}): Me => ({
  id: "me",
  name: "Ayşe Demir",
  email: "a@x.test",
  role,
  client_id: role === "client" ? "A" : null,
  client_name: role === "client" ? "Alfa" : null,
  locale: "tr",
  theme: "light",
  csrf: "c",
  view_as: null,
  ...extra,
});

export function renderAt(path: string, pattern: string, element: ReactNode) {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={qc}>
      <ToastProvider>
        <MemoryRouter initialEntries={[path]}>
          <Routes>
            <Route path={pattern} element={element} />
            <Route path="*" element={<p>elsewhere</p>} />
          </Routes>
        </MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
  );
}
