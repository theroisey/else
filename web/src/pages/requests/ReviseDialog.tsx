import { useEffect, useState } from "react";
import { faCircleExclamation } from "@fortawesome/free-solid-svg-icons";
import { useWrite } from "../../api/money";
import type { FileMeta, RequestDetail } from "../../api/requests";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { FilePicker } from "../../ui/FilePicker";
import { useToast } from "../../ui/Toast";
import { useErrorToast } from "../common";
import { t } from "../../i18n";

/** Demo `A.revise`. */
export function ReviseDialog({ open, q, onClose }: { open: boolean; q: RequestDetail; onClose: () => void }) {
  const [reason, setReason] = useState("");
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
    if (!reason.trim()) return toast(t("req.reviseRequired"), faCircleExclamation);
    try {
      await w.run(`/api/requests/${q.id}/revise`, {
        reason: reason.trim(),
        file_ids: files.map((f) => f.id),
      });
      setReason("");
      setFiles([]);
      onClose();
      toast(t("ev.revision"));
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title={t("req.revise")}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="pri" disabled={w.pending || uploading} onClick={submit}>
            {t("req.revise")}
          </Button>
        </>
      }
    >
      <label className="fld">
        {t("req.revisePlaceholder")}
        <textarea aria-label={t("req.revisePlaceholder")} required value={reason} onChange={(e) => setReason(e.target.value)} />
      </label>
      <FilePicker clientId={q.client_id} files={files} onChange={setFiles} onBusy={setUploading} />
    </Dialog>
  );
}
