import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, api, setCsrf } from "./client";

afterEach(() => {
  vi.unstubAllGlobals();
  setCsrf(null);
  localStorage.clear();
});

function stubFetch(status: number, body: unknown) {
  const fn = vi.fn(async () => new Response(body === null ? "" : JSON.stringify(body), { status }));
  vi.stubGlobal("fetch", fn);
  return fn;
}

describe("api", () => {
  it("adds X-CSRF on writes only and sends same-origin credentials", async () => {
    const fn = stubFetch(200, { ok: true });
    setCsrf("tok");
    await api("POST", "/api/x", { a: 1 });
    await api("GET", "/api/y");
    const [, post] = fn.mock.calls[0] as unknown as [string, RequestInit];
    const [, get] = fn.mock.calls[1] as unknown as [string, RequestInit];
    expect((post.headers as Record<string, string>)["x-csrf"]).toBe("tok");
    expect((get.headers as Record<string, string>)["x-csrf"]).toBeUndefined();
    expect(post.credentials).toBe("same-origin");
    expect(JSON.stringify(localStorage)).not.toContain("tok");
  });

  it("throws ApiError with status and code", async () => {
    stubFetch(422, { error: "invalid_code" });
    await expect(api("POST", "/api/auth/verify", {})).rejects.toEqual(new ApiError(422, "invalid_code"));
  });
});
