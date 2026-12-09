import { describe, expect, it, vi, afterEach } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Select } from "./Select";

const options = [
  { value: "eur", label: "Euro" },
  { value: "usd", label: "Dolar" },
  { value: "try", label: "Türk lirası" },
];

function setup(value = "eur") {
  const onChange = vi.fn();
  render(<Select name="cur" value={value} options={options} onChange={onChange} />);
  const button = screen.getByRole("button");
  return { onChange, button };
}

afterEach(cleanup);

describe("Select", () => {
  it("shows the selected label on the button", () => {
    const { button } = setup("usd");
    expect(button).toHaveTextContent("Dolar");
    expect(button).toHaveAttribute("aria-expanded", "false");
  });

  it("ArrowDown then Enter picks the second option", () => {
    const { onChange, button } = setup();
    fireEvent.keyDown(button, { key: "ArrowDown" });
    expect(screen.getByRole("listbox")).toBeInTheDocument();
    fireEvent.keyDown(button, { key: "ArrowDown" });
    fireEvent.keyDown(button, { key: "Enter" });
    expect(onChange).toHaveBeenCalledWith("usd");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });

  it("Escape closes without a change", () => {
    const { onChange, button } = setup();
    fireEvent.click(button);
    expect(screen.getByRole("listbox")).toBeInTheDocument();
    fireEvent.keyDown(button, { key: "ArrowDown" });
    fireEvent.keyDown(button, { key: "Escape" });
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    expect(onChange).not.toHaveBeenCalled();
  });

  it("hover highlights an option with class hi", () => {
    const { button } = setup();
    fireEvent.click(button);
    const opts = screen.getAllByRole("option");
    fireEvent.mouseEnter(opts[2]);
    expect(opts[2]).toHaveClass("hi");
    expect(opts[0]).not.toHaveClass("hi");
  });

  it("only the selected option carries the diamond class sel", () => {
    const { button } = setup("try");
    fireEvent.click(button);
    const opts = screen.getAllByRole("option");
    fireEvent.mouseEnter(opts[0]);
    expect(opts.map((o) => o.getAttribute("aria-selected"))).toEqual(["false", "false", "true"]);
    expect(opts.filter((o) => o.classList.contains("sel"))).toEqual([opts[2]]);
  });

  it("type-ahead uses Turkish lower-case", () => {
    const { onChange, button } = setup();
    fireEvent.click(button);
    fireEvent.keyDown(button, { key: "T" });
    fireEvent.keyDown(button, { key: "Enter" });
    expect(onChange).toHaveBeenCalledWith("try");
  });

  it("Home and End move to the ends; disabled options are not picked", () => {
    const onChange = vi.fn();
    render(
      <Select
        name="x"
        value="a"
        options={[
          { value: "a", label: "A" },
          { value: "b", label: "B" },
          { value: "c", label: "C", disabled: true },
        ]}
        onChange={onChange}
      />,
    );
    const button = screen.getByRole("button");
    fireEvent.click(button);
    fireEvent.keyDown(button, { key: "End" });
    fireEvent.keyDown(button, { key: "Enter" });
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.keyDown(button, { key: "Home" });
    fireEvent.keyDown(button, { key: "ArrowDown" });
    fireEvent.keyDown(button, { key: " " });
    expect(onChange).toHaveBeenCalledWith("b");
  });

  it("keeps the active option visible without scrolling the page or dialog", () => {
    const spy = vi.fn();
    const orig = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = spy;
    try {
      const { button } = setup();
      fireEvent.click(button);
      fireEvent.keyDown(button, { key: "ArrowDown" });
      expect(screen.getByRole("listbox")).toBeInTheDocument();
      expect(spy).not.toHaveBeenCalled();
    } finally {
      Element.prototype.scrollIntoView = orig;
    }
  });
});
