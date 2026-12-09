import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, render, renderHook, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { useCharges, useWrite } from "./money";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("useWrite", () => {
  it("resolves when the write succeeds, without waiting for list refetches", async () => {
    let gets = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_: string, init?: RequestInit) => {
        if ((init?.method ?? "GET") === "GET") {
          gets += 1;
          // The first load answers; every refetch hangs.
          if (gets > 1) return new Promise<Response>(() => {});
          return new Response(JSON.stringify({ rows: [], remaining: [] }));
        }
        return new Response(JSON.stringify({ id: "x" }));
      }),
    );
    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const wrapper = ({ children }: { children: ReactNode }) => <QueryClientProvider client={qc}>{children}</QueryClientProvider>;
    const { result } = renderHook(() => ({ list: useCharges({ status: "open" }), w: useWrite<object, { id: string }>("POST") }), { wrapper });
    await waitFor(() => expect(result.current.list.isSuccess).toBe(true));
    let out: { id: string } | undefined;
    await act(async () => {
      out = await Promise.race([result.current.w.run("/api/x", {}), new Promise<undefined>((r) => setTimeout(() => r(undefined), 500))]);
    });
    expect(out).toEqual({ id: "x" });
    expect(result.current.w.pending).toBe(false);
  });
});

describe("useWrite request ids", () => {
  it("keeps the id for a retry of the same write and renews it when the write changes", async () => {
    const ids: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_: string, init?: RequestInit) => {
        ids.push(JSON.parse(String(init?.body)).request_id);
        throw new TypeError("network down");
      }),
    );
    const qc = new QueryClient();
    const wrapper = ({ children }: { children: ReactNode }) => <QueryClientProvider client={qc}>{children}</QueryClientProvider>;
    const { result } = renderHook(() => useWrite<object, unknown>("POST"), { wrapper });
    for (const [path, body] of [
      ["/api/charges/A/payments", { amount: 100 }],
      ["/api/charges/A/payments", { amount: 100 }],
      ["/api/charges/B/payments", { amount: 100 }],
    ] as const) {
      await act(async () => {
        await result.current.run(path, body).catch(() => {});
      });
    }
    expect(ids[0]).toBe(ids[1]);
    expect(ids[2]).not.toBe(ids[1]);
  });
});

describe("useCharges", () => {
  it("does not fetch while disabled", async () => {
    const f = vi.fn(async () => new Response("{}"));
    vi.stubGlobal("fetch", f);
    const qc = new QueryClient();
    function C() {
      useCharges({ status: "open" }, false);
      return null;
    }
    render(
      <QueryClientProvider client={qc}>
        <C />
      </QueryClientProvider>,
    );
    await new Promise((r) => setTimeout(r, 50));
    expect(f).not.toHaveBeenCalled();
  });
});
