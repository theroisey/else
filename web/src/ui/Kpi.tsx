import type { ReactNode } from "react";
import type { IconDefinition } from "@fortawesome/fontawesome-svg-core";
import { Icon } from "./Icon";

type Props = { icon?: IconDefinition; label: string; sub?: ReactNode; tone?: "da" | "ok" | "ac"; bar?: number; children: ReactNode };

/** Demo `kpi`: label, big value, italic sub line and an optional progress bar. */
export function Kpi({ icon, label, sub, tone, bar, children }: Props) {
  return (
    <div className={`kpi${tone ? " " + tone : ""}`}>
      <div className="l">
        {icon && <Icon icon={icon} />}
        {label}
      </div>
      <div className="v">{children}</div>
      {sub != null && sub !== "" && <div className="s">{sub}</div>}
      {bar != null && (
        <div className="bar">
          <span style={{ width: `${Math.max(2, Math.min(100, bar))}%` }} />
        </div>
      )}
    </div>
  );
}
