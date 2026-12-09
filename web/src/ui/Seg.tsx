/** Demo `seg` tab strip. */
export function Seg<T extends string>({
  items,
  value,
  onChange,
}: {
  items: [T, string, number?][];
  value: T;
  onChange: (v: T) => void;
}) {
  return (
    <div className="seg" role="tablist">
      {items.map(([id, label, count]) => (
        <button key={id} type="button" role="tab" aria-selected={value === id} onClick={() => onChange(id)}>
          {label}
          {count != null && <span className="c">{count}</span>}
        </button>
      ))}
    </div>
  );
}
