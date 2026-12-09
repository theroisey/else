import { useEffect, useState } from "react";
import { useNavigate } from "react-router";
import { faCircleExclamation } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useClients, useWrite } from "../../api/money";
import {
  useRequestTargets,
  type FileMeta,
  type Priority,
  type ReqType,
  type RequestDetail,
} from "../../api/requests";
import { t } from "../../i18n";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { FilePicker } from "../../ui/FilePicker";
import { Choice, SelectField, TextField } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { roleOf, useErrorToast } from "../common";

const TYPES: ReqType[] = ["bug", "change", "new", "ads", "question"];
const PRIORITIES: Priority[] = ["normal", "urgent"];

/** Demo `A.newReq`. `clientId` preselects the client (from a client page). */
export function NewRequestDialog({
  open,
  me,
  clientId,
  onClose,
}: {
  open: boolean;
  me: Me;
  clientId?: string;
  onClose: () => void;
}) {
  const role = roleOf(me);
  const own = me.view_as?.client_id ?? me.client_id ?? "";
  const { data: clients = [] } = useClients();
  const choosable = clients.filter((c) => !c.archived);
  const [client, setClient] = useState(clientId ?? own);
  const cid = role === "client" ? own : client || choosable[0]?.id || "";
  const { data: targets = [] } = useRequestTargets(open ? cid : "");
  const [to, setTo] = useState("dev");
  const [title, setTitle] = useState("");
  const [type, setType] = useState<ReqType>("bug");
  const [priority, setPriority] = useState<Priority>("normal");
  const [text, setText] = useState("");
  const [files, setFiles] = useState<FileMeta[]>([]);
  const [uploading, setUploading] = useState(false);
  const w = useWrite<object, RequestDetail>("POST");
  const toast = useToast();
  const fail = useErrorToast();
  const nav = useNavigate();
  const freshId = w.fresh;
  useEffect(() => {
    if (open) freshId();
  }, [open, freshId]);

  const pickClient = (v: string) => {
    // Files are staged for one client, and partners differ per client: start over.
    setClient(v);
    setTo("dev");
    setFiles([]);
  };
  const submit = async () => {
    if (!title.trim())
      return toast(t("err.title_required"), faCircleExclamation);
    if (!text.trim())
      return toast(t("err.description_required"), faCircleExclamation);
    try {
      const r = await w.run("/api/requests", {
        client_id: cid,
        target: to === "dev" ? "dev" : "partner",
        ...(to === "dev" ? {} : { partner_id: to }),
        title: title.trim(),
        type,
        priority,
        description: text.trim(),
        file_ids: files.map((f) => f.id),
      });
      onClose();
      toast("Talebiniz iletildi");
      nav(`/requests/${r.id}`);
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title="Yeni talep"
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Vazgeç</Button>
          <Button
            variant="pri"
            disabled={w.pending || uploading || !cid}
            onClick={submit}
          >
            Talebi gönder
          </Button>
        </>
      }
    >
      {role !== "client" && (
        <SelectField
          label="Müşteri"
          name="c"
          value={cid}
          onChange={pickClient}
          options={choosable.map((c) => ({ value: c.id, label: c.name }))}
        />
      )}
      <Choice
        label="Kime"
        name="to"
        value={to}
        onChange={setTo}
        options={[
          ["dev", t("req.dev")] as [string, string],
          ...targets.map(
            (p) => [p.id, `Ortak · ${p.name}`] as [string, string],
          ),
        ]}
      />
      {targets.length === 0 && (
        <span className="h">Bu müşterinin ortağı yok.</span>
      )}
      <TextField
        label="Başlık"
        value={title}
        onChange={setTitle}
        required
        placeholder="Kısaca ne gerekiyor?"
      />
      <div className="grid2">
        <SelectField
          label="Tür"
          name="ty"
          value={type}
          onChange={(v) => setType(v as ReqType)}
          options={TYPES.map((x) => ({ value: x, label: t(`req.type.${x}`) }))}
        />
        <SelectField
          label="Öncelik"
          name="pr"
          value={priority}
          onChange={(v) => setPriority(v as Priority)}
          options={PRIORITIES.map((x) => ({
            value: x,
            label: t(`req.priority.${x}`),
          }))}
        />
      </div>
      <label className="fld">
        Açıklama
        <textarea
          aria-label="Açıklama"
          required
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder="Ne oluyor, ne olmasını istiyorsunuz?"
        />
      </label>
      {cid && (
        <FilePicker
          clientId={cid}
          files={files}
          onChange={setFiles}
          onBusy={setUploading}
          hint="Görsel, PDF, Word, Excel ya da video. Dosya başına en fazla 25 MB."
        />
      )}
    </Dialog>
  );
}
