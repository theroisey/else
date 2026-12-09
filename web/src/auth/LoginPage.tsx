import { useRef, useState, type ClipboardEvent, type FormEvent, type KeyboardEvent } from "react";
import { useNavigate } from "react-router";
import { useQueryClient } from "@tanstack/react-query";
import { faArrowLeft, faArrowRight } from "@fortawesome/free-solid-svg-icons";
import { api, setCsrf } from "../api/client";
import { t } from "../i18n";
import { Icon } from "../ui/Icon";
import { LoginArt } from "./LoginArt";

/** Two-step email-code sign-in (demo `loginHtml`). */
export function LoginPage() {
  const [step, setStep] = useState<1 | 2>(1);
  const [email, setEmail] = useState("");
  const [digits, setDigits] = useState(["", "", "", "", "", ""]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const inputs = useRef<(HTMLInputElement | null)[]>([]);
  const qc = useQueryClient();
  const navigate = useNavigate();

  const sendCode = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await api("POST", "/api/auth/code", { email });
      setDigits(["", "", "", "", "", ""]);
      setStep(2);
      setTimeout(() => inputs.current[0]?.focus(), 0);
    } catch {
      setError(t("login.failed"));
    } finally {
      setBusy(false);
    }
  };

  const verify = async (e: FormEvent) => {
    e.preventDefault();
    const code = digits.join("");
    setBusy(true);
    setError(null);
    try {
      const res = await api<{ csrf: string }>("POST", "/api/auth/verify", { email, code });
      setCsrf(res.csrf);
      await qc.invalidateQueries({ queryKey: ["me"] });
      navigate("/", { replace: true });
    } catch {
      setError(t("login.badCode"));
      setBusy(false);
    }
  };

  const setDigit = (i: number, raw: string) => {
    const v = raw.replace(/\D/g, "").slice(-1);
    const next = [...digits];
    next[i] = v;
    setDigits(next);
    if (v && i < 5) inputs.current[i + 1]?.focus();
  };
  const onKey = (i: number, e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Backspace" && !digits[i] && i > 0) inputs.current[i - 1]?.focus();
  };
  const onPaste = (e: ClipboardEvent<HTMLInputElement>) => {
    const v = e.clipboardData.getData("text").replace(/\D/g, "").slice(0, 6);
    if (!v) return;
    e.preventDefault();
    const next = ["", "", "", "", "", ""].map((_, i) => v[i] ?? "");
    setDigits(next);
    inputs.current[Math.min(v.length, 5)]?.focus();
  };

  return (
    <div className="login">
      <div className="lart">
        <LoginArt />
      </div>
      <div className="lform">
        {step === 1 ? (
          <form className="lbox" onSubmit={sendCode}>
            <div>
              <h1>{t("login.title")}</h1>
              <p className="lead">{t("login.lead")}</p>
            </div>
            <label className="fld">
              {t("login.email")}
              <input name="email" type="email" required autoComplete="email" value={email} onChange={(e) => setEmail(e.target.value)} />
            </label>
            {error && (
              <p className="note" role="alert">
                {error}
              </p>
            )}
            <button className="btn pri" type="submit" disabled={busy}>
              {t("login.send")}
              <Icon icon={faArrowRight} />
            </button>
            <p className="small muted invite">{t("login.invite")}</p>
          </form>
        ) : (
          <form className="lbox" onSubmit={verify}>
            <div>
              <h1>{t("login.codeTitle")}</h1>
              <p className="lead">
                <b className="lead-mail">{email}</b> {t("login.codeLead")}
              </p>
            </div>
            <div className="fld">
              {t("login.code")}
              <div className="otp">
                {digits.map((d, i) => (
                  <input
                    key={i}
                    ref={(el) => {
                      inputs.current[i] = el;
                    }}
                    className="oi"
                    inputMode="numeric"
                    maxLength={1}
                    aria-label={t("login.digitN", { n: i + 1 })}
                    autoComplete={i === 0 ? "one-time-code" : "off"}
                    value={d}
                    onChange={(e) => setDigit(i, e.target.value)}
                    onKeyDown={(e) => onKey(i, e)}
                    onPaste={onPaste}
                  />
                ))}
              </div>
            </div>
            {error && (
              <p className="note" role="alert">
                {error}
              </p>
            )}
            <button className="btn pri" type="submit" disabled={busy || digits.join("").length !== 6}>
              {t("login.submit")}
            </button>
            <button
              className="btn ghost"
              type="button"
              onClick={() => {
                setStep(1);
                setError(null);
              }}
            >
              <Icon icon={faArrowLeft} />
              {t("login.back")}
            </button>
            <p className="small muted invite">{t("login.invite")}</p>
          </form>
        )}
      </div>
    </div>
  );
}
