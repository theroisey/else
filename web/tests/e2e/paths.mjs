import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
export const E2E_DIR = path.resolve(here, "../../test-results/e2e-data");
export const CODE_FILE = path.join(E2E_DIR, "code.txt");
/** One admin per Playwright project, so the 60 s code cooldown never collides. */
export const adminEmail = (project) => `admin-${project}@else.test`;
export const PROJECTS = ["desktop", "mobile"];
/** A second admin per project for the money flows, so its login never meets the login spec's cooldown. */
export const moneyAdminEmail = (project) => `money-admin-${project}@else.test`;
/** Users the money spec invites through the API. */
export const partnerEmail = (project) => `partner-${project}@else.test`;
export const clientEmail = (project) => `client-${project}@else.test`;
/** A third admin per project for the request flows, plus the users that spec invites. */
export const reqAdminEmail = (project) => `req-admin-${project}@else.test`;
export const reqPartnerEmail = (project) => `partner-req-${project}@else.test`;
export const reqClientEmail = (project) => `client-req-${project}@else.test`;
/** A fourth admin per project for the work flows, plus the partner that spec invites. */
export const workAdminEmail = (project) => `work-admin-${project}@else.test`;
export const workPartnerEmail = (project) => `partner-work-${project}@else.test`;
/** A fifth admin per project for the surfaces flows, plus the users that spec invites. */
export const surfAdminEmail = (project) => `surf-admin-${project}@else.test`;
export const surfPartnerEmail = (project) => `partner-surf-${project}@else.test`;
export const surfClientEmail = (project) => `client-surf-${project}@else.test`;
/** A sixth admin per project for the visual pass. */
export const visAdminEmail = (project) => `vis-admin-${project}@else.test`;
/** A seventh admin per project for the motion checks. */
export const motionAdminEmail = (project) => `motion-admin-${project}@else.test`;
/** An eighth admin per project for the shell chrome checks. */
export const chromeAdminEmail = (project) => `chrome-admin-${project}@else.test`;
/** A ninth admin per project for the overlay checks. */
export const overlayAdminEmail = (project) => `overlay-admin-${project}@else.test`;
