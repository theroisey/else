import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, render, screen } from "@testing-library/react";
import { Dialog } from "./Dialog";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Dialog", () => {
  it("names each dialog by its own title when several are mounted", () => {
    render(
      <>
        <Dialog open={false} title="Ödeme gir" onClose={() => {}}>
          a
        </Dialog>
        <Dialog open title="Yeni hizmet" onClose={() => {}}>
          b
        </Dialog>
      </>,
    );
    expect(screen.getByRole("dialog", { name: "Yeni hizmet" })).toBeInTheDocument();
  });

  it("plays the whole 200 ms exit before it closes", () => {
    vi.useFakeTimers();
    const ui = (open: boolean) => (
      <Dialog open={open} title="A" onClose={() => {}}>
        x
      </Dialog>
    );
    const { rerender, container } = render(ui(true));
    const d = container.querySelector("dialog")!;
    rerender(ui(false));
    expect(d).toHaveClass("closing");
    act(() => vi.advanceTimersByTime(190));
    expect(d.open).toBe(true);
    act(() => vi.advanceTimersByTime(100));
    expect(d.open).toBe(false);
    expect(d).not.toHaveClass("closing");
  });

  it("reopening during the exit shows it again", () => {
    vi.useFakeTimers();
    const ui = (open: boolean) => (
      <Dialog open={open} title="A" onClose={() => {}}>
        x
      </Dialog>
    );
    const { rerender, container } = render(ui(true));
    const d = container.querySelector("dialog")!;
    rerender(ui(false));
    act(() => vi.advanceTimersByTime(50));
    rerender(ui(true));
    act(() => vi.advanceTimersByTime(500));
    expect(d.open).toBe(true);
    expect(d).not.toHaveClass("closing");
  });
});
