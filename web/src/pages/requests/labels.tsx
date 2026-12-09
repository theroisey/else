import type { ReqStatus } from "../../api/requests";
import { t } from "../../i18n";
import { Badge, type Tone } from "../../ui/Badge";

const TONE: Record<ReqStatus, Tone> = {
  new: "in",
  review: "",
  working: "wa",
  info: "wa",
  approval: "ac",
  done: "ok",
  cancelled: "",
};

/** Demo `rbadge`. */
export const ReqBadge = ({ status }: { status: ReqStatus }) => (
  <Badge tone={TONE[status]}>{t(`req.status.${status}`)}</Badge>
);

export const STATUSES: ReqStatus[] = [
  "new",
  "review",
  "working",
  "info",
  "approval",
  "done",
  "cancelled",
];
