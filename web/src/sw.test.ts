import fs from "node:fs";
import path from "node:path";
import { describe, expect, it, vi } from "vitest";

type Listener = (e: unknown) => void;

function loadWorker() {
  const code = fs.readFileSync(path.resolve(process.cwd(), "public/sw.js"), "utf8");
  const listeners: Record<string, Listener> = {};
  const shown: { title: string; opts: { body: string; data: { u: string } } }[] = [];
  const openWindow = vi.fn(async () => null);
  const scope = {
    addEventListener: (t: string, f: Listener) => (listeners[t] = f),
    registration: {
      showNotification: (title: string, opts: { body: string; data: { u: string } }) => {
        shown.push({ title, opts });
        return Promise.resolve();
      },
    },
    location: { origin: "https://else.test" },
    clients: { matchAll: async () => [], openWindow },
  };
  new Function("self", code)(scope);
  const wait = (p: Promise<unknown>) => p;
  return { listeners, shown, openWindow, wait };
}

describe("service worker", () => {
  it("shows the event label and keeps links on this origin", async () => {
    const w = loadWorker();
    for (const u of ["//evil.test/x", "/\\evil.test", "https://evil.test/", "/requests/r1"]) {
      let done: Promise<unknown> = Promise.resolve();
      w.listeners.push({ data: { json: () => ({ n: 1000, k: "handover", u }) }, waitUntil: (p: Promise<unknown>) => (done = p) });
      await done;
    }
    expect(w.shown.map((s) => s.opts.data.u)).toEqual(["/requests", "/requests", "/requests", "/requests/r1"]);
    expect(w.shown[0].opts.body).toBe("#1000 · Devredildi");
  });

  it("shows a reminder without a number and keeps its tab link", async () => {
    const w = loadWorker();
    let done: Promise<unknown> = Promise.resolve();
    w.listeners.push({ data: { json: () => ({ k: "reminder", u: "/tasks?t=rem" }) }, waitUntil: (p: Promise<unknown>) => (done = p) });
    await done;
    expect(w.shown[0].opts.body).toBe("Hatırlatıcı");
    expect(w.shown[0].opts.data.u).toBe("/tasks?t=rem");
  });

  it("labels in the recipient's language, falling back to Turkish", async () => {
    const w = loadWorker();
    for (const l of ["de", "en", "xx", undefined]) {
      let done: Promise<unknown> = Promise.resolve();
      w.listeners.push({
        data: { json: () => ({ n: 7, k: "created", u: "/requests/r1", l }) },
        waitUntil: (p: Promise<unknown>) => (done = p),
      });
      await done;
    }
    expect(w.shown.map((s) => s.opts.body)).toEqual(["#7 · Neue Anfrage", "#7 · New request", "#7 · Yeni talep", "#7 · Yeni talep"]);
  });

  it("opens only same-origin URLs on click", async () => {
    const w = loadWorker();
    let done: Promise<unknown> = Promise.resolve();
    w.listeners.notificationclick({
      notification: { close() {}, data: { u: "//evil.test/x" } },
      waitUntil: (p: Promise<unknown>) => (done = p),
    });
    await done;
    expect(w.openWindow).toHaveBeenCalledWith("https://else.test/requests");
  });
});
