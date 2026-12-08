import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
export const E2E_DIR = path.resolve(here, "../../test-results/e2e-data");
export const CODE_FILE = path.join(E2E_DIR, "code.txt");
/** One admin per Playwright project, so the 60 s code cooldown never collides. */
export const adminEmail = (project) => `admin-${project}@else.test`;
export const PROJECTS = ["desktop", "mobile"];
