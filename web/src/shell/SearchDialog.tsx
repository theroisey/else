import { useEffect, useState } from "react";
import { useNavigate } from "react-router";
import { faBuilding, faInbox, faListCheck, faMagnifyingGlass } from "@fortawesome/free-solid-svg-icons";
import { api } from "../api/client";
import type { ReqStatus } from "../api/requests";
import { t } from "../i18n";
import { Dialog } from "../ui/Dialog";
import { Empty } from "../ui/Empty";
import { Icon } from "../ui/Icon";

export type Hit = { kind: "client" | "request" | "task"; id: string; title: string; sub: string };

const ICON = { client: faBuilding, request: faInbox, task: faListCheck };
const path = (h: Hit) => (h.kind === "client" ? `/clients/${h.id}` : h.kind === "request" ? `/requests/${h.id}` : "/tasks");
/** The server sends the request status as a code; the label is the UI's. */
const subText = (h: Hit) => {
  if (h.kind === "client") return t("role.client");
  if (h.kind === "task") return `${t("search.task")} · ${h.sub}`;
  const parts = h.sub.split(" · ");
  const status = parts.pop() ?? "";
  return [...parts, t(`req.status.${status as ReqStatus}`)].join(" · ");
};

/** Demo `A.search` / `doSearch`: one field, up to eight results across clients, requests and tasks. */
export function SearchDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const nav = useNavigate();
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<Hit[] | null>(null);
  useEffect(() => {
    if (!open) {
      setQ("");
      setHits(null);
    }
  }, [open]);
  useEffect(() => {
    const term = q.trim();
    if (!term) {
      setHits(null);
      return;
    }
    let live = true;
    const tm = setTimeout(() => {
      api<Hit[]>("GET", `/api/search?q=${encodeURIComponent(term)}`)
        .then((r) => live && setHits(r))
        .catch(() => live && setHits([]));
    }, 200);
    return () => {
      live = false;
      clearTimeout(tm);
    };
  }, [q]);
  const go = (h: Hit) => {
    onClose();
    nav(path(h));
  };
  return (
    <Dialog open={open} title={t("shell.searchLabel")} onClose={onClose}>
      <label className="sinput">
        <Icon icon={faMagnifyingGlass} />
        <input
          value={q}
          onChange={(e) => setQ(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && hits?.length) {
              e.preventDefault();
              go(hits[0]);
            }
          }}
          placeholder={t("search.placeholder")}
          autoComplete="off"
          aria-label={t("shell.searchLabel")}
          autoFocus
        />
      </label>
      <div className="sres">
        {hits && !hits.length && <Empty icon={faMagnifyingGlass}>{t("search.none")}</Empty>}
        {hits?.map((h) => (
          <button key={`${h.kind}${h.id}`} type="button" onClick={() => go(h)}>
            <span className="ico">
              <Icon icon={ICON[h.kind]} />
            </span>
            <span style={{ minWidth: 0 }}>
              <span className="t">{h.title}</span>
              <br />
              <span className="d">{subText(h)}</span>
            </span>
          </button>
        ))}
      </div>
    </Dialog>
  );
}
