// Starts the real `else` binary for browser tests: temp DATA_DIR, seeded admin, dev mailer.
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  CODE_FILE,
  E2E_DIR,
  PROJECTS,
  adminEmail,
  moneyAdminEmail,
  reqAdminEmail,
  surfAdminEmail,
  visAdminEmail,
  motionAdminEmail,
  chromeAdminEmail,
  overlayAdminEmail,
  workAdminEmail,
} from "./paths.mjs";

const port = process.argv[2] ?? "18090";
const here = path.dirname(fileURLToPath(import.meta.url));
const bin = process.env.ELSE_BIN ?? path.resolve(here, "../../../target/debug/else");
const webDir = process.env.WEB_DIR ?? path.resolve(here, "../../dist");

fs.rmSync(E2E_DIR, { recursive: true, force: true });
fs.mkdirSync(path.join(E2E_DIR, "data"), { recursive: true });

const env = {
  ...process.env,
  DATA_DIR: path.join(E2E_DIR, "data"),
  WEB_DIR: webDir,
  HTTP_ADDRESS: `127.0.0.1:${port}`,
  PUBLIC_ORIGIN: `http://127.0.0.1:${port}`,
  COOKIE_SECURE: "false",
  ELSE_DEV: "1",
  ELSE_TEST_CODE_FILE: CODE_FILE,
};
for (const p of PROJECTS) {
  execFileSync(bin, ["create-admin", "--email", adminEmail(p), "--name", "Ayşe Demir", "--force"], { env, stdio: "inherit" });
  execFileSync(bin, ["create-admin", "--email", moneyAdminEmail(p), "--name", "Deniz Yılmaz", "--force"], { env, stdio: "inherit" });
  execFileSync(bin, ["create-admin", "--email", reqAdminEmail(p), "--name", `Ezgi Talep ${p}`, "--force"], { env, stdio: "inherit" });
  execFileSync(bin, ["create-admin", "--email", workAdminEmail(p), "--name", `Ece İş ${p}`, "--force"], { env, stdio: "inherit" });
  execFileSync(bin, ["create-admin", "--email", surfAdminEmail(p), "--name", `Ebru Yüzey ${p}`, "--force"], { env, stdio: "inherit" });
  execFileSync(bin, ["create-admin", "--email", visAdminEmail(p), "--name", `Vera Görsel ${p}`, "--force"], { env, stdio: "inherit" });
  execFileSync(bin, ["create-admin", "--email", motionAdminEmail(p), "--name", `Mert Hareket ${p}`, "--force"], { env, stdio: "inherit" });
  execFileSync(bin, ["create-admin", "--email", chromeAdminEmail(p), "--name", `Cem Çerçeve ${p}`, "--force"], { env, stdio: "inherit" });
  execFileSync(bin, ["create-admin", "--email", overlayAdminEmail(p), "--name", `Oya Katman ${p}`, "--force"], { env, stdio: "inherit" });
}
const child = spawn(bin, ["serve"], { env, stdio: "inherit" });
const stop = () => child.kill("SIGINT");
process.on("SIGINT", stop);
process.on("SIGTERM", stop);
child.on("exit", (code) => process.exit(code ?? 0));
