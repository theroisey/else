import { describe, expect, it } from "vitest";
import { formatMinor, parseMinor, toInput } from "./money";

describe("parseMinor", () => {
  it.each([
    ["1.234,56", 2, 123456n],
    ["1234.5", 2, 123450n],
    ["0,01", 2, 1n],
    [" 12 500,00 ", 2, 1250000n],
    ["1.234", 0, 1234n],
    ["1,234", 3, 1234n],
    ["12,3456", 2, null],
    ["-5", 2, null],
    ["0", 2, null],
    ["", 2, null],
    ["abc", 2, null],
    ["1,2,3", 2, null],
    ["99999999999999999999", 2, null],
  ] as const)("parseMinor(%s, %i) = %s", (s, e, want) => {
    expect(parseMinor(s, e)).toBe(want);
  });
});

describe("formatMinor", () => {
  it("formats per exponent without floats", () => {
    expect(formatMinor(123456, "EUR", 2)).toBe("€1.234,56");
    expect(formatMinor(1234, "JPY", 0)).toBe("¥1.234");
    expect(formatMinor(-500, "TRY", 2)).toBe("-₺5,00");
    expect(formatMinor(1, "USD", 2)).toBe("$0,01");
  });
});

describe("toInput", () => {
  it("prints minor units as an editable Turkish amount", () => {
    expect(toInput(600000, 2)).toBe("6000,00");
    expect(toInput(5, 2)).toBe("0,05");
    expect(toInput(1234, 0)).toBe("1234");
  });
});
