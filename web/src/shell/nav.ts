import type { IconDefinition } from "@fortawesome/fontawesome-svg-core";
import {
  faBuilding,
  faClockRotateLeft,
  faFolder,
  faHandshake,
  faHouse,
  faInbox,
  faLayerGroup,
  faListCheck,
  faReceipt,
  faSliders,
  faUsers,
  faWallet,
} from "@fortawesome/free-solid-svg-icons";
import type { Role } from "../api/client";
import { t, type Key } from "../i18n";

export type NavItem = { page: string; label: string; icon: IconDefinition };
export type NavEntry = { heading: string } | NavItem;

const h = (heading: Key): NavEntry => ({ heading: t(heading) });
const i = (page: string, label: Key, icon: IconDefinition): NavEntry => ({ page, label: t(label), icon });

/** Exactly the approved demo's NAV per role, in the active locale (built on each call). */
const build = (): Record<Role, NavEntry[]> => ({
  admin: [
    h("nav.daily"),
    i("today", "nav.today", faHouse),
    i("requests", "nav.requests", faInbox),
    i("tasks", "nav.tasks", faListCheck),
    i("clients", "nav.clients", faBuilding),
    h("nav.accounts"),
    i("charges", "nav.charges", faReceipt),
    i("services", "nav.services", faLayerGroup),
    i("partners", "nav.partners", faHandshake),
    i("expenses", "nav.expenses", faWallet),
    h("nav.admin"),
    i("users", "nav.users", faUsers),
    i("audit", "nav.audit", faClockRotateLeft),
    i("settings", "nav.settings", faSliders),
  ],
  partner: [
    h("nav.daily"),
    i("today", "nav.today", faHouse),
    i("requests", "nav.requests", faInbox),
    i("tasks", "nav.tasks", faListCheck),
    h("nav.account"),
    i("clients", "nav.myClients", faBuilding),
    i("account", "nav.earnings", faHandshake),
    i("settings", "nav.settings", faSliders),
  ],
  client: [
    h("nav.myAccount"),
    i("today", "nav.summary", faHouse),
    i("charges", "nav.payments", faReceipt),
    i("services", "nav.myServices", faLayerGroup),
    h("nav.contact"),
    i("requests", "nav.requests", faInbox),
    i("files", "nav.files", faFolder),
    i("settings", "nav.settings", faSliders),
  ],
});

export const navFor = (role: Role) => build()[role];
export const items = (role: Role) => navFor(role).filter((e): e is NavItem => "page" in e);
