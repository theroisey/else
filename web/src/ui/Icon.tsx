import type { IconDefinition } from "@fortawesome/fontawesome-svg-core";
import { FontAwesomeIcon } from "@fortawesome/react-fontawesome";

/** Font Awesome (free-solid) icon inside an `<i>`, so the demo's `i` selectors style it. */
export function Icon({ icon, className }: { icon: IconDefinition; className?: string }) {
  return (
    <i className={className} aria-hidden="true">
      <FontAwesomeIcon icon={icon} />
    </i>
  );
}
