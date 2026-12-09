import { useEffect, useState } from "react";
import { faCircleExclamation } from "@fortawesome/free-solid-svg-icons";
import { useWrite } from "../../api/money";
import type { FileMeta, RequestDetail } from "../../api/requests";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { FilePicker } from "../../ui/FilePicker";
import { useToast } from "../../ui/Toast";
import { useErrorToast } from "../common";

/** Demo `A.revise`. */
export function ReviseDialog({
  open,
  q,
  onClose,
}: {
  open: boolean;
  q: RequestDetail;
  onClose: () => void;
}) {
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
    if (!reason.trim())
      return toast("Neyin değişmesi gerektiğini yazın", faCircleExclamation);
    try {
      await w.run(`/api/requests/${q.id}/revise`, {
        reason: reason.trim(),
        file_ids: files.map((f) => f.id),
      });
      setReason("");
      setFiles([]);
      onClose();
      toast("Revizyon istendi");
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title="Revizyon iste"
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Vazgeç</Button>
          <Button
            variant="pri"
            disabled={w.pending || uploading}
            onClick={submit}
          >
            Revizyon iste
          </Button>
        </>
      }
    >
      <label className="fld">
        Neyin değişmesi gerekiyor?
        <textarea
          aria-label="Neyin değişmesi gerekiyor?"
          required
          value={reason}
          onChange={(e) => setReason(e.target.value)}
        />
      </label>
      <FilePicker
        clientId={q.client_id}
        files={files}
        onChange={setFiles}
        onBusy={setUploading}
      />
    </Dialog>
  );
}
