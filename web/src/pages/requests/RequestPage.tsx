import { useEffect, useRef, useState } from "react";
import { useParams } from "react-router";
import { useQueryClient } from "@tanstack/react-query";
import {
  faBoxOpen,
  faCircleExclamation,
  faLock,
  faPaperPlane,
  faRightLeft,
} from "@fortawesome/free-solid-svg-icons";
import { api, type Me } from "../../api/client";
import { useWrite } from "../../api/money";
import {
  useAdmins,
  useRequest,
  type FileMeta,
  type RequestDetail,
  type ReqStatus,
} from "../../api/requests";
import { t } from "../../i18n";
import { Button } from "../../ui/Button";
import { FilePicker } from "../../ui/FilePicker";
import { SelectField } from "../../ui/Form";
import { Icon } from "../../ui/Icon";
import { useToast } from "../../ui/Toast";
import { Av, Back, fd, Head, roleOf, short, useErrorToast } from "../common";
import { DeliverDialog } from "./DeliverDialog";
import { ReqBadge } from "./labels";
import { ReviseDialog } from "./ReviseDialog";
import { Thread } from "./Thread";
import { TransferDialog } from "./TransferDialog";

const FREE: ReqStatus[] = ["new", "review", "working", "info"];

/** Demo `P.request`. */
export function RequestPage({ me }: { me: Me }) {
  const { id = "" } = useParams();
  const { data: q } = useRequest(id);
  const qc = useQueryClient();
  const marked = useRef<string | null>(null);
  useEffect(() => {
    if (!q || marked.current === id) return;
    marked.current = id;
    api("POST", "/api/notifications/read", {
      request_id: crypto.randomUUID(),
      request: id,
    })
      .then(() => qc.invalidateQueries({ queryKey: ["notifications"] }))
      .catch(() => {});
  }, [q, id, qc]);
  if (!q) return null;
  return <Body q={q} me={me} />;
}

function Body({ q, me }: { q: RequestDetail; me: Me }) {
  const role = roleOf(me);
  const meId = me.view_as?.id ?? me.id;
  const closed = q.status === "done" || q.status === "cancelled";
  const handler = q.can_handle && !closed;
  const { data: admins = [] } = useAdmins(
    handler && role === "admin" && q.target === "dev",
  );
  const act = useWrite<object, RequestDetail>("POST");
  const toast = useToast();
  const fail = useErrorToast();
  const [dialog, setDialog] = useState<
    null | "deliver" | "revise" | "transfer"
  >(null);
  const run = async (action: string, body: object, done?: string) => {
    try {
      await act.run(`/api/requests/${q.id}/${action}`, body);
      if (done) toast(done);
    } catch (e) {
      fail(e);
    }
  };
  const statusOptions = [
    ...FREE.map((s) => ({ value: s, label: t(`req.status.${s}`) })),
    ...(FREE.includes(q.status)
      ? []
      : [
          {
            value: q.status,
            label: t(`req.status.${q.status}`),
            disabled: true,
          },
        ]),
  ];
  return (
    <>
      <Back to="/requests" label="Talepler" />
      <Head
        title={q.title}
        sub={`#${q.number} · ${short(q.client_name)} · ${q.opened_by_name ?? "—"} açtı, ${fd(q.created_at)}`}
      />
      <div className="rq">
        <div className="thread">
          <Thread
            q={q}
            meId={meId}
            busy={act.pending}
            onApprove={() =>
              run("approve", {}, "Teşekkürler, talep tamamlandı")
            }
            onRevise={() => setDialog("revise")}
          />
          {closed ? (
            <div className="note">
              <Icon icon={faLock} />
              <span>
                Bu talep kapandı. Yeni bir konu için yeni talep açabilirsiniz.
              </span>
            </div>
          ) : (
            <Compose q={q} />
          )}
        </div>
        <aside className="card meta">
          <header className="ch">
            <h2>Ayrıntılar</h2>
            <ReqBadge status={q.status} />
          </header>
          <div className="cb">
            <dl>
              <dt>Kime</dt>
              <dd>{q.target === "dev" ? t("req.dev") : q.partner_name}</dd>
              <dt>Atanan</dt>
              <dd>
                {q.assignee_name ? (
                  <span
                    className="cellu"
                    style={{ justifyContent: "flex-end" }}
                  >
                    <Av name={q.assignee_name} sm />
                    {q.assignee_name}
                  </span>
                ) : (
                  <span className="muted">—</span>
                )}
              </dd>
              <dt>Tür</dt>
              <dd>{t(`req.type.${q.type}`)}</dd>
              <dt>Öncelik</dt>
              <dd>
                {q.priority === "urgent" ? (
                  <span className="neg">{t("req.priority.urgent")}</span>
                ) : (
                  t("req.priority.normal")
                )}
              </dd>
              <dt>Açılış</dt>
              <dd>{fd(q.created_at)}</dd>
            </dl>
          </div>
          {handler && (
            <div className="acts2">
              <SelectField
                label="Durum"
                name="st"
                value={q.status}
                options={statusOptions}
                onChange={(v) => v !== q.status && run("status", { status: v })}
              />
              {role === "admin" && q.target === "dev" && (
                <SelectField
                  label="Atanan"
                  name="as"
                  value={q.assignee_id ?? ""}
                  options={[
                    { value: "", label: t("req.unassigned") },
                    ...admins.map((a) => ({ value: a.id, label: a.name })),
                  ]}
                  onChange={(v) =>
                    v !== (q.assignee_id ?? "") &&
                    run(
                      "assign",
                      { assignee_id: v || null },
                      v ? "Atandı ve görevlerine eklendi" : undefined,
                    )
                  }
                />
              )}
              <Button
                variant="pri"
                disabled={q.status === "approval"}
                onClick={() => setDialog("deliver")}
              >
                <Icon icon={faBoxOpen} />
                Teslim et
              </Button>
              <Button onClick={() => setDialog("transfer")}>
                <Icon icon={faRightLeft} />
                {q.target === "dev" ? "Ortağa devret" : "Yazılıma devret"}
              </Button>
              <Button
                variant="ghost"
                className="danger"
                disabled={act.pending}
                onClick={() => run("cancel", {}, "Talep iptal edildi")}
              >
                Talebi iptal et
              </Button>
            </div>
          )}
          {q.requester_side && !closed && !q.can_handle && (
            <div className="acts2">
              <Button
                variant="ghost"
                className="danger"
                disabled={act.pending}
                onClick={() => run("cancel", {}, "Talep geri çekildi")}
              >
                Talebi geri çek
              </Button>
            </div>
          )}
        </aside>
      </div>
      <DeliverDialog
        open={dialog === "deliver"}
        q={q}
        onClose={() => setDialog(null)}
      />
      <ReviseDialog
        open={dialog === "revise"}
        q={q}
        onClose={() => setDialog(null)}
      />
      <TransferDialog
        open={dialog === "transfer"}
        q={q}
        onClose={() => setDialog(null)}
      />
    </>
  );
}

/** Demo `.compose`: reply with text and files. */
function Compose({ q }: { q: RequestDetail }) {
  const [text, setText] = useState("");
  const [files, setFiles] = useState<FileMeta[]>([]);
  const [uploading, setUploading] = useState(false);
  const w = useWrite<object, RequestDetail>("POST");
  const toast = useToast();
  const fail = useErrorToast();
  const send = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!text.trim() && !files.length)
      return toast(t("err.message_empty"), faCircleExclamation);
    try {
      await w.run(`/api/requests/${q.id}/messages`, {
        body: text.trim(),
        file_ids: files.map((f) => f.id),
      });
      setText("");
      setFiles([]);
    } catch (err) {
      fail(err);
    }
  };
  return (
    <form className="compose" onSubmit={send}>
      <textarea
        aria-label="Mesaj"
        placeholder="Bir yanıt yazın…"
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
      <div className="cr">
        <FilePicker
          compact
          clientId={q.client_id}
          files={files}
          onChange={setFiles}
          onBusy={setUploading}
        />
        <Button
          variant="pri"
          size="sm"
          type="submit"
          disabled={w.pending || uploading}
        >
          <Icon icon={faPaperPlane} />
          Gönder
        </Button>
      </div>
    </form>
  );
}
