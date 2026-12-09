import { afterEach, describe, expect, it, vi } from "vitest";
import { fetchMe } from "../api/client";
import { meAs, mockApi } from "../test-utils";
import { todayIso } from "./common";

afterEach(() => vi.unstubAllGlobals());

describe("todayIso", () => {
  it("follows the server's date once /api/me is loaded", async () => {
    mockApi({ "GET /api/me": { ...meAs("admin"), today: "2031-02-03" } });
    await fetchMe();
    expect(todayIso()).toBe("2031-02-03");
  });
});
