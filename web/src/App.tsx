import { useEffect, useRef } from "react";
import { Navigate, Route, Routes, useParams } from "react-router";
import { ScrollReset } from "./shell/ScrollReset";
import { useMe, type Me } from "./api/client";
import { LoginPage } from "./auth/LoginPage";
import { TasksPage } from "./pages/tasks/TasksPage";
import { TodayPage } from "./pages/today/TodayPage";
import { UsersPage } from "./pages/users/UsersPage";
import { AuditPage } from "./pages/audit/AuditPage";
import { Placeholder } from "./pages/Placeholder";
import { ClientPage } from "./pages/clients/ClientPage";
import { ClientsPage } from "./pages/clients/ClientsPage";
import { ServicesPage } from "./pages/services/ServicesPage";
import { ChargesPage } from "./pages/charges/ChargesPage";
import { ExpensesPage } from "./pages/expenses/ExpensesPage";
import { AccountPage, PartnerPage } from "./pages/partners/PartnerPage";
import { PartnersPage } from "./pages/partners/PartnersPage";
import { Settings } from "./pages/Settings";
import { RequestsPage } from "./pages/requests/RequestsPage";
import { RequestPage } from "./pages/requests/RequestPage";
import { FilesPage } from "./pages/files/FilesPage";
import { items } from "./shell/nav";
import { Shell } from "./shell/Shell";
import { useSplash } from "./shell/Splash";
import { applyTheme, watchSystemTheme } from "./theme";
import { browserLocale, setLocale } from "./i18n";

/** Detail routes and the nav entry they belong to. */
const DETAIL: Record<string, string> = { clients: "clients", partners: "partners", requests: "requests" };

function content(page: string, id: string | undefined, me: Me, label: string) {
  if (id) {
    if (page === "clients") return <ClientPage me={me} />;
    if (page === "partners") return <PartnerPage me={me} />;
    if (page === "requests") return <RequestPage me={me} />;
    return null;
  }
  switch (page) {
    case "settings":
      return <Settings me={me} />;
    case "clients":
      return <ClientsPage me={me} />;
    case "services":
      return <ServicesPage me={me} />;
    case "charges":
      return <ChargesPage me={me} />;
    case "partners":
      return <PartnersPage me={me} />;
    case "account":
      return <AccountPage me={me} />;
    case "expenses":
      return <ExpensesPage me={me} />;
    case "requests":
      return <RequestsPage me={me} />;
    case "files":
      return <FilesPage me={me} />;
    case "tasks":
      return <TasksPage me={me} />;
    case "today":
      return <TodayPage me={me} />;
    case "users":
      return <UsersPage me={me} />;
    case "audit":
      return <AuditPage me={me} />;
    default:
      return <Placeholder title={label} />;
  }
}

function Page({ me }: { me: Me }) {
  const { page = "today", id } = useParams();
  const role = me.view_as?.role ?? me.role;
  const item = items(role).find((n) => n.page === (id ? DETAIL[page] : page));
  const body = item && content(page, id, me, item.label);
  if (!item || !body) return <Navigate to="/" replace />;
  return (
    <Shell me={me} page={item.page}>
      {body}
    </Shell>
  );
}

export function App() {
  useSplash();
  const { data: me, isPending } = useMe();
  const theme = useRef(me?.theme ?? "system");
  // Before any child renders: the signed-in user's own language (kept during view-as),
  // or the browser's on the login page.
  setLocale(me?.locale ?? browserLocale());
  useEffect(() => {
    if (me) {
      theme.current = me.theme;
      applyTheme(me.theme);
    }
  }, [me]);
  useEffect(() => watchSystemTheme(() => theme.current), []);

  if (isPending) return null;
  return (
    <>
      <ScrollReset />
      <Routes>
        <Route path="/login" element={me ? <Navigate to="/" replace /> : <LoginPage />} />
        <Route path="/" element={me ? <Page me={me} /> : <Navigate to="/login" replace />} />
        <Route path="/:page" element={me ? <Page me={me} /> : <Navigate to="/login" replace />} />
        <Route path="/:page/:id" element={me ? <Page me={me} /> : <Navigate to="/login" replace />} />
      </Routes>
    </>
  );
}
