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

export type NavItem = { page: string; label: string; icon: IconDefinition };
export type NavEntry = { heading: string } | NavItem;

const h = (heading: string): NavEntry => ({ heading });
const i = (page: string, label: string, icon: IconDefinition): NavEntry => ({ page, label, icon });

/** Exactly the approved demo's NAV per role. */
export const NAV: Record<Role, NavEntry[]> = {
  admin: [
    h("Günlük"),
    i("today", "Bugün", faHouse),
    i("requests", "Talepler", faInbox),
    i("tasks", "Görevler", faListCheck),
    i("clients", "Müşteriler", faBuilding),
    h("Hesaplar"),
    i("charges", "Borç ve ödemeler", faReceipt),
    i("services", "Hizmetler", faLayerGroup),
    i("partners", "Ortaklar", faHandshake),
    i("expenses", "Giderler", faWallet),
    h("Yönetim"),
    i("users", "Kullanıcılar", faUsers),
    i("audit", "Değişiklik geçmişi", faClockRotateLeft),
    i("settings", "Ayarlar", faSliders),
  ],
  partner: [
    h("Günlük"),
    i("today", "Bugün", faHouse),
    i("requests", "Talepler", faInbox),
    i("tasks", "Görevler", faListCheck),
    h("Hesap"),
    i("clients", "Müşterilerim", faBuilding),
    i("account", "Kazançlarım", faHandshake),
    i("settings", "Ayarlar", faSliders),
  ],
  client: [
    h("Hesabım"),
    i("today", "Özet", faHouse),
    i("charges", "Ödemeler", faReceipt),
    i("services", "Hizmetlerim", faLayerGroup),
    h("İletişim"),
    i("requests", "Talepler", faInbox),
    i("files", "Dosyalar", faFolder),
    i("settings", "Ayarlar", faSliders),
  ],
};

export const items = (role: Role) => NAV[role].filter((e): e is NavItem => "page" in e);
