import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useLocation, useNavigate } from "react-router";
import { useQueryClient } from "@tanstack/react-query";
import { faChevronRight, faEllipsis, faEye, faMagnifyingGlass } from "@fortawesome/free-solid-svg-icons";
import { api, type Me } from "../api/client";
import { Logo } from "../auth/Logo";
import { t } from "../i18n";
import { Dialog } from "../ui/Dialog";
import { Icon } from "../ui/Icon";
import { items, navFor } from "./nav";
import { useRequests } from "../api/requests";
import { useReminders } from "../api/work";
import { SearchDialog } from "./SearchDialog";
import { Bell } from "./Notifications";

const initials = (n: string) =>
  n
    .split(" ")
    .filter(Boolean)
    .slice(0, 2)
    .map((w) => w[0])
    .join("")
    .toLocaleUpperCase("tr");

function Avatar({ name, role }: { name: string; role: Me["role"] }) {
  const cls = role === "admin" ? "a" : role === "partner" ? "p" : "";
  return (
    <span className={`av ${cls}`} title={name}>
      {initials(name)}
    </span>
  );
}

export function Shell({ me, page, children }: { me: Me; page: string; children: ReactNode }) {
  const navigate = useNavigate();
  const location = useLocation();
  const qc = useQueryClient();
  const [more, setMore] = useState(false);
  const [searching, setSearching] = useState(false);
  const [bell, setBell] = useState(false);
  const closeBell = useCallback(() => setBell(false), []);
  useEffect(closeBell, [location.pathname, closeBell]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearching(true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  const viewed = me.view_as;
  const role = viewed?.role ?? me.role;
  const nav = navFor(role);
  const mob = items(role);
  // Demo `openReqCount`: what waits on the client, or everything still open for the team.
  const { data: openReqs } = useRequests("open");
  const waiting = role === "client" ? ["approval", "info"] : ["new", "review", "info", "approval"];
  const reqCount = (openReqs?.rows ?? []).filter((r) => waiting.includes(r.status)).length;
  // In-app reminder notice: the viewer's own reminders whose time has come and that are not done.
  const { data: reminders } = useReminders(role !== "client");
  const remCount = (reminders ?? []).filter((h) => h.fired && !h.done && h.owner_id === (viewed?.id ?? me.id)).length;
  const go = (p: string) => {
    setMore(false);
    navigate(p === "today" ? "/" : `/${p}`);
  };
  const exitView = async () => {
    await api("DELETE", "/api/view-as");
    await qc.invalidateQueries();
  };
  const who = viewed ?? me;
  const sub = [t(`role.${who.role}`), who.client_name].filter(Boolean).join(" · ");

  return (
    // `anim` and `enter` stay on: `main` is keyed by the route, so a new page mounts fresh
    // nodes that animate once, also when their data arrives later. A re-render keeps the
    // same nodes and does not replay anything.
    <div id="app-root" className="anim">
      {viewed && (
        <div className="viewas">
          <Icon icon={faEye} />
          <span>
            {viewed.name} {t("shell.viewing")}
          </span>
          <button type="button" className="btn sm" onClick={exitView}>
            {t("shell.exitView")}
          </button>
        </div>
      )}
      <div className="shell">
        <nav className="side" aria-label={t("shell.mainNav")}>
          <div className="brand">
            <Logo />
            <span className="bdiv" />
            <span className="bname">ELSE</span>
          </div>
          {nav.map((e) =>
            "heading" in e ? (
              <div key={e.heading} className="navh">
                {e.heading}
              </div>
            ) : (
              <button
                key={e.page}
                type="button"
                className="nav"
                aria-current={page === e.page ? "page" : undefined}
                onClick={() => go(e.page)}
              >
                <Icon icon={e.icon} />
                <span>{e.label}</span>
                {e.page === "requests" && reqCount > 0 && <span className="cnt">{reqCount}</span>}
                {e.page === "tasks" && remCount > 0 && <span className="cnt">{remCount}</span>}
              </button>
            ),
          )}
          <div className="me">
            <Avatar name={who.name} role={who.role} />
            <div className="who">
              <div className="n">{who.name}</div>
              <div className="r">{sub}</div>
            </div>
          </div>
        </nav>
        <div className="main">
          <div className="top">
            <div className="mbrand">
              <Logo />
              <span className="bdiv" />
              <span className="bname">ELSE</span>
            </div>
            <button type="button" className="search" aria-label={t("shell.searchLabel")} onClick={() => setSearching(true)}>
              <Icon icon={faMagnifyingGlass} />
              <span>{t("shell.search")}</span>
              <kbd>⌘K</kbd>
            </button>
            <Bell open={bell} onToggle={() => setBell((b) => !b)} onClose={closeBell} />
          </div>
          <main key={location.pathname} className="content enter" id="main" tabIndex={-1}>
            {children}
          </main>
        </div>
      </div>
      <nav className="bnav" aria-label={t("shell.bottomNav")}>
        {mob.slice(0, 4).map((n) => (
          <button key={n.page} type="button" aria-current={page === n.page ? "page" : undefined} onClick={() => go(n.page)}>
            <Icon icon={n.icon} />
            {n.label.split(" ")[0]}
          </button>
        ))}
        <button type="button" onClick={() => setMore(true)}>
          <Icon icon={faEllipsis} />
          {t("shell.more")}
        </button>
      </nav>
      <Dialog open={more} title={t("shell.menu")} onClose={() => setMore(false)}>
        <ul className="rows menu-rows">
          {mob.map((n) => (
            <li key={n.page} className="click" onClick={() => go(n.page)}>
              <div className="lm">
                <span className="ico">
                  <Icon icon={n.icon} />
                </span>
                <div className="t">{n.label}</div>
              </div>
              <Icon icon={faChevronRight} className="chev" />
            </li>
          ))}
        </ul>
      </Dialog>
      <SearchDialog open={searching} onClose={() => setSearching(false)} />
    </div>
  );
}
