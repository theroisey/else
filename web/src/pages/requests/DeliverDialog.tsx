import { useEffect, useState } from "react";
import { faCircleExclamation, faCircleInfo } from "@fortawesome/free-solid-svg-icons";
import { useWrite } from "../../api/money";
import type { FileMeta, RequestDetail } from "../../api/requests";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { FilePicker } from "../../ui/FilePicker";
import { Icon } from "../../ui/Icon";
import { useToast } from "../../ui/Toast";
import { useErrorToast } from "../common";
import { t } from "../../i18n";

/** Demo `A.deliver`. */
export function DeliverDialog({ open, q, onClose }: { open: boolean; q: RequestDetail; onClose: () => void }) {
  const [text, setText] = useState("");
  const [files, setFiles] = useState<FileMeta[]>([]);
  const [uploading, setUploading] = useState(false);
  const w = useWrite<object, RequestDetail>("POST");
  const toast = useToast();
  const fail = useErrorToast();
  const freshId = w.fresh;
  useEffect(() => {
    if (open) freshId();
  }, [open, freshId]);
  const submit = async () => {
    if (!text.trim()) return toast(t("req.deliverRequired"), faCircleExclamation);
    try {
      await w.run(`/api/requests/${q.id}/deliver`, {
        body: text.trim(),
        file_ids: files.map((f) => f.id),
      });
      setText("");
      setFiles([]);
      onClose();
      toast("Teslim edildi, onay bekleniyor");
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title={t("req.deliver")}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="pri" disabled={w.pending || uploading} onClick={submit}>
            {t("req.deliver")}
          </Button>
        </>
      }
    >
      <label className="fld">
        {t("req.deliverNote")}
        <textarea
          aria-label={t("req.deliverNote")}
          required
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder={t("req.deliverPlaceholder")}
        />
      </label>
      <FilePicker
        clientId={q.client_id}
        files={files}
        onChange={setFiles}
        onBusy={setUploading}
        hint={t("req.deliverHint")}
      />
      <p className="note">
        <Icon icon={faCircleInfo} />
        <span>{t("req.deliverNoteLead")}</span>
      </p>
    </Dialog>
  );
}
