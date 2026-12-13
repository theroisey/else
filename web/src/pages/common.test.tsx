import { afterEach, describe, expect, it, vi } from "vitest";
import { fetchMe } from "../api/client";
import { meAs, mockApi } from "../test-utils";
import { greeting, todayIso } from "./common";

afterEach(() => vi.unstubAllGlobals());

describe("todayIso", () => {
  it("follows the server's date once /api/me is loaded", async () => {
    mockApi({ "GET /api/me": { ...meAs("admin"), today: "2031-02-03" } });
    await fetchMe();
    expect(todayIso()).toBe("2031-02-03");
  });
});

describe("greeting", () => {
  it("follows the hour of the day", () => {
    expect(greeting("Ayşe", 4)).toBe("İyi akşamlar, Ayşe");
    expect(greeting("Ayşe", 5)).toBe("Günaydın, Ayşe");
    expect(greeting("Ayşe", 11)).toBe("Günaydın, Ayşe");
    expect(greeting("Ayşe", 12)).toBe("İyi günler, Ayşe");
    expect(greeting("Ayşe", 17)).toBe("İyi günler, Ayşe");
    expect(greeting("Ayşe", 18)).toBe("İyi akşamlar, Ayşe");
    expect(greeting("Ayşe", 23)).toBe("İyi akşamlar, Ayşe");
  });
});
