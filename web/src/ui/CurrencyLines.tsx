import { formatMinor, type Total } from "../money";

/** One line per currency (demo `curLines`); currencies are never added together. */
export function CurrencyLines({ totals, empty = "—" }: { totals: Total[]; empty?: string }) {
  if (!totals.length) return <div className="muted cempty">{empty}</div>;
  return (
    <>
      {totals.map((t) => (
        <div key={t.currency} className="cu">
          {formatMinor(t.amount, t.currency)}
        </div>
      ))}
    </>
  );
}

/** Plain stacked amounts (demo `curText`). */
export function CurrencyText({ totals }: { totals: Total[] }) {
  if (!totals.length) return <span className="muted">—</span>;
  return (
    <>
      {totals.map((t) => (
        <div key={t.currency}>{formatMinor(t.amount, t.currency)}</div>
      ))}
    </>
  );
}
