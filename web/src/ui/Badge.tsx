import type { ReactNode } from "react";

export type Tone = "" | "ok" | "wa" | "da" | "in" | "ac";

/** Demo `bd` status badge. */
export function Badge({ tone = "", children }: { tone?: Tone; children: ReactNode }) {
  return <span className={`bd${tone ? " " + tone : ""}`}>{children}</span>;
}
