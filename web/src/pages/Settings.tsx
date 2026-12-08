import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router";
import { api, setCsrf, type Me, type Theme } from "../api/client";
import { t } from "../i18n";
import { applyTheme } from "../theme";
import { useToast } from "../ui/Toast";
import { faTriangleExclamation } from "@fortawesome/free-solid-svg-icons";

/** Settings: appearance (theme) and sign-out. Profile and notifications arrive in Plan 5. */
export function Settings({ me }: { me: Me }) {
  const qc = useQueryClient();
  const navigate = useNavigate();
  const readOnly = !!me.view_as;
  const toast = useToast();
  const [theme, setLocalTheme] = useState<Theme>(me.theme);
  const setTheme = async (next: Theme) => {
    const previous = theme;
    setLocalTheme(next);
    applyTheme(next);
    try {
      qc.setQueryData(["me"], await api<Me>("PATCH", "/api/me", { theme: next }));
    } catch {
      setLocalTheme(previous);
      applyTheme(previous);
      toast(t("settings.saveFailed"), faTriangleExclamation);
    }
  };
  const logout = async () => {
    try {
      await api("POST", "/api/auth/logout");
    } catch {
      // An expired session is already signed out on the server; finish locally.
    }
    setCsrf(null);
    qc.setQueryData(["me"], null);
    navigate("/login", { replace: true });
  };
  const themes: [Theme, string][] = [
    ["light", t("settings.light")],
    ["dark", t("settings.dark")],
    ["system", t("settings.system")],
  ];
  return (
    <>
      <header className="ph">
        <div>
          <h1>Ayarlar</h1>
        </div>
      </header>
      <div className="grid2c">
        <section className="card">
          <header className="ch">
            <h2>{t("settings.appearance")}</h2>
          </header>
          <div className="cb">
            <div className="fld">
              {t("settings.theme")}
              <div className="choice" role="radiogroup" aria-label={t("settings.theme")}>
                {themes.map(([value, label]) => (
                  <label key={value}>
                    <input
                      type="radio"
                      name="theme"
                      value={value}
                      checked={theme === value}
                      disabled={readOnly}
                      onChange={() => setTheme(value)}
                    />
                    {label}
                  </label>
                ))}
              </div>
            </div>
          </div>
        </section>
        <section className="card">
          <header className="ch">
            <h2>{t("settings.session")}</h2>
          </header>
          <div className="cb">
            <button type="button" className="btn" onClick={logout}>
              {t("settings.logout")}
            </button>
          </div>
        </section>
      </div>
    </>
  );
}
