import type { InputHTMLAttributes, ReactNode } from "react";
import { Select, type SelectOption } from "./Select";
import { t, type Key } from "../i18n";
import { decimalSep } from "../money";

type TextProps = Omit<InputHTMLAttributes<HTMLInputElement>, "onChange" | "value"> & {
  label: string;
  value: string;
  onChange: (v: string) => void;
  hint?: ReactNode;
};

/** Demo `fld` text input. The input carries the label as its accessible name. */
export function TextField({ label, value, onChange, hint, ...rest }: TextProps) {
  return (
    <label className="fld">
      {label}
      <input aria-label={label} value={value} onChange={(e) => onChange(e.target.value)} {...rest} />
      {hint && <span className="h">{hint}</span>}
    </label>
  );
}

/** Amount input: free text, parsed to minor units by the caller. */
export const MoneyField = (p: Omit<TextProps, "inputMode">) => <TextField inputMode="decimal" placeholder={`0${decimalSep()}00`} {...p} />;

export function SelectField({
  label,
  name,
  value,
  options,
  onChange,
  hint,
}: {
  label: string;
  name: string;
  value: string;
  options: SelectOption[];
  onChange: (v: string) => void;
  hint?: ReactNode;
}) {
  return (
    <div className="fld">
      {label}
      <Select name={name} value={value} options={options} onChange={onChange} aria-label={label} />
      {hint && <span className="h">{hint}</span>}
    </div>
  );
}

/** Demo `choice` radio group. */
export function Choice<T extends string>({
  label,
  name,
  value,
  options,
  onChange,
}: {
  label: string;
  name: string;
  value: T;
  options: [T, string][];
  onChange: (v: T) => void;
}) {
  return (
    <div className="fld">
      {label}
      <div className="choice" role="radiogroup" aria-label={label}>
        {options.map(([v, text]) => (
          <label key={v}>
            <input type="radio" name={name} value={v} checked={value === v} onChange={() => onChange(v)} />
            {text}
          </label>
        ))}
      </div>
    </div>
  );
}

export const currencyOptions = (codes: readonly string[]): SelectOption[] => {
  const names: Record<string, Key> = { EUR: "cur.EUR", USD: "cur.USD", TRY: "cur.TRY", GBP: "cur.GBP" };
  return codes.map((c) => ({ value: c, label: names[c] ? `${c} · ${t(names[c])}` : c }));
};
