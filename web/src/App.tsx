import { useEffect, useRef } from "react";
import { Navigate, Route, Routes, useParams } from "react-router";
import { useMe, type Me } from "./api/client";
import { LoginPage } from "./auth/LoginPage";
import { Placeholder } from "./pages/Placeholder";
import { Settings } from "./pages/Settings";
import { items } from "./shell/nav";
import { Shell } from "./shell/Shell";
import { useSplash } from "./shell/Splash";
import { applyTheme, watchSystemTheme } from "./theme";

function Page({ me }: { me: Me }) {
  const { page = "today" } = useParams();
  const role = me.view_as?.role ?? me.role;
  const item = items(role).find((n) => n.page === page);
  if (!item) return <Navigate to="/" replace />;
  return (
    <Shell me={me} page={page}>
      {page === "settings" ? <Settings me={me} /> : <Placeholder title={item.label} />}
    </Shell>
  );
}

export function App() {
  useSplash();
  const { data: me, isPending } = useMe();
  const theme = useRef(me?.theme ?? "system");
  useEffect(() => {
    if (me) {
      theme.current = me.theme;
      applyTheme(me.theme);
    }
  }, [me]);
  useEffect(() => watchSystemTheme(() => theme.current), []);

  if (isPending) return null;
  return (
    <Routes>
      <Route path="/login" element={me ? <Navigate to="/" replace /> : <LoginPage />} />
      <Route path="/" element={me ? <Page me={me} /> : <Navigate to="/login" replace />} />
      <Route path="/:page" element={me ? <Page me={me} /> : <Navigate to="/login" replace />} />
    </Routes>
  );
}
