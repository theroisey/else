import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router";
import { api, setCsrf, type Locale, type Me, type Theme } from "../api/client";
import { ProfileCard } from "./settings/ProfileCard";
import { t } from "../i18n";
import { applyTheme } from "../theme";
import { useToast } from "../ui/Toast";
import { faCircleExclamation, faCircleInfo, faTriangleExclamation } from "@fortawesome/free-solid-svg-icons";
import { useWrite } from "../api/money";
import { disablePush, enablePush, pushState, pushSupported } from "../push";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { SelectField, TextField } from "../ui/Form";
import { roleOf, useErrorToast } from "./common";

const LOCALES: [Locale, string][] = [
  ["tr", "Türkçe"],
  ["en", "English"],
  ["ro", "Română"],
  ["de", "Deutsch"],
  ["fr", "Français"],
];

/** Settings: profile, appearance and language, notifications, the admin's request settings and sign-out. */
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
  const [locale, setLocalLocale] = useState<Locale>(me.locale);
  const setLocale = async (next: Locale) => {
    const previous = locale;
    setLocalLocale(next);
    try {
      qc.setQueryData(["me"], await api<Me>("PATCH", "/api/me", { locale: next }));
    } catch {
      setLocalLocale(previous);
      toast(t("settings.saveFailed"), faTriangleExclamation);
    }
  };
  const logout = async () => {
    // A shared device must not keep receiving this user's notifications.
    await disablePush().catch(() => {});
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
        <ProfileCard me={me} />
        <Notifications readOnly={readOnly} />
        {roleOf(me) === "admin" && !readOnly && <RequestSettings />}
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
            {readOnly ? null : (
              <SelectField
                label="Dil"
                name="locale"
                value={locale}
                onChange={(v) => setLocale(v as Locale)}
                options={LOCALES.map(([value, label]) => ({ value, label }))}
                hint="Çeviriler hazırlanıyor."
              />
            )}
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

/** Demo `Bildirimler` card: web push on this device; e-mail is only for login codes. */
function Notifications({ readOnly }: { readOnly: boolean }) {
  const toast = useToast();
  const [on, setOn] = useState(false);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    let live = true;
    pushState()
      .then((v) => live && setOn(v))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, []);
  const toggle = async (next: boolean) => {
    setBusy(true);
    try {
      if (next) {
        if (!pushSupported()) return toast("Bu tarayıcı bildirim desteklemiyor", faCircleInfo);
        if (await enablePush()) {
          setOn(true);
          toast("Bu cihazda bildirimler açıldı");
        } else {
          toast("Bildirim izni verilmedi", faCircleInfo);
        }
      } else {
        await disablePush();
        setOn(false);
        toast("Bildirimler kapatıldı");
      }
    } catch {
      toast(t("settings.saveFailed"), faTriangleExclamation);
    } finally {
      setBusy(false);
    }
  };
  return (
    <section className="card">
      <header className="ch">
        <h2>Bildirimler</h2>
      </header>
      <div className="cb flush">
        <ul className="rows">
          <li>
            <div>
              <div className="t">Telefona bildirim</div>
              <div className="d">Yeni talep, mesaj ve teslimlerde bu cihaza bildirim gelir.</div>
            </div>
            <input
              type="checkbox"
              className="switch"
              aria-label="Telefona bildirim"
              checked={on}
              disabled={busy || readOnly}
              onChange={(e) => void toggle(e.target.checked)}
            />
          </li>
          <li>
            <div>
              <div className="t">E-posta</div>
              <div className="d">Yalnızca giriş kodu gönderilir. Başka e-posta gitmez.</div>
            </div>
            <Badge>Sabit</Badge>
          </li>
        </ul>
      </div>
    </section>
  );
}

/** Admin: how long a delivery waits before it is approved automatically. */
function RequestSettings() {
  const { data } = useQuery({
    queryKey: ["settings"],
    queryFn: () => api<{ auto_approve_days: number }>("GET", "/api/settings"),
  });
  const [days, setDays] = useState<string | null>(null);
  const w = useWrite<object, { auto_approve_days: number }>("PATCH");
  const toast = useToast();
  const fail = useErrorToast();
  const value = days ?? (data ? String(data.auto_approve_days) : "");
  const save = async () => {
    const n = Number(value);
    if (!/^\d+$/.test(value.trim()) || n < 1 || n > 90) return toast(t("err.days_invalid"), faCircleExclamation);
    try {
      await w.run("/api/settings", { auto_approve_days: n });
      setDays(null);
      toast("Kaydedildi");
    } catch (e) {
      fail(e);
    }
  };
  return (
    <section className="card">
      <header className="ch">
        <h2>Talepler</h2>
      </header>
      <div className="cb">
        <TextField
          label="Otomatik onay süresi (gün)"
          inputMode="numeric"
          value={value}
          onChange={setDays}
          hint="Teslimden sonra bu süre içinde yanıt gelmezse talep kendiliğinden tamamlanır."
        />
        <div style={{ marginTop: 14 }}>
          <Button disabled={w.pending || !data} onClick={save}>
            Kaydet
          </Button>
        </div>
      </div>
    </section>
  );
}
