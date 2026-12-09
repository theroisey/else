import type { IconDefinition } from "@fortawesome/fontawesome-svg-core";
import { faInbox } from "@fortawesome/free-solid-svg-icons";
import { Icon } from "./Icon";

/** Demo `empty` placeholder row. */
export function Empty({ icon = faInbox, children }: { icon?: IconDefinition; children: string }) {
  return (
    <div className="empty">
      <Icon icon={icon} />
      {children}
    </div>
  );
}
