import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { Dialog } from "./Dialog";

afterEach(cleanup);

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
});
