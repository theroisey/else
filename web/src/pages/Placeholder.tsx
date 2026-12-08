/** Destination not built yet: title only, no sample data. */
export function Placeholder({ title }: { title: string }) {
  return (
    <header className="ph">
      <div>
        <h1>{title}</h1>
      </div>
    </header>
  );
}
