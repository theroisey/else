import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { CurrencyLines } from "./CurrencyLines";

afterEach(cleanup);

describe("CurrencyLines", () => {
  it("renders one line per currency and never a combined total", () => {
    render(
      <CurrencyLines
        totals={[
          { currency: "EUR", amount: 600000 },
          { currency: "TRY", amount: 50000 },
        ]}
      />,
    );
    expect(screen.getByText("€6.000,00")).toBeInTheDocument();
    expect(screen.getByText("₺500,00")).toBeInTheDocument();
  });

  it("renders the empty text when there is nothing", () => {
    render(<CurrencyLines totals={[]} empty="Borcunuz yok" />);
    expect(screen.getByText("Borcunuz yok")).toBeInTheDocument();
  });
});
