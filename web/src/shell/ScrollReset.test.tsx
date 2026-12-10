import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, render } from "@testing-library/react";
import { MemoryRouter, useNavigate, type NavigateFunction } from "react-router";
import { ScrollReset } from "./ScrollReset";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

let nav: NavigateFunction = () => {};
function Grab() {
  nav = useNavigate();
  return null;
}

const setup = () => {
  const scroll = vi.spyOn(window, "scrollTo").mockImplementation(() => {});
  render(
    <MemoryRouter initialEntries={["/", "/requests"]} initialIndex={0}>
      <ScrollReset />
      <Grab />
    </MemoryRouter>,
  );
  scroll.mockClear();
  return scroll;
};

describe("ScrollReset", () => {
  it("starts a pushed page at the top", () => {
    const scroll = setup();
    act(() => nav("/tasks"));
    expect(scroll).toHaveBeenCalledWith(0, 0);
  });

  it("starts a replaced page at the top", () => {
    const scroll = setup();
    act(() => nav("/clients", { replace: true }));
    expect(scroll).toHaveBeenCalledWith(0, 0);
  });

  it("leaves back and forward to the browser", () => {
    const scroll = setup();
    act(() => nav(1));
    expect(scroll).not.toHaveBeenCalled();
  });

  it("does not scroll when only the query string changes", () => {
    const scroll = setup();
    act(() => nav("/?filter=open"));
    expect(scroll).not.toHaveBeenCalled();
  });
});
