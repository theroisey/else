import { useEffect, useState } from "react";
import {
  faCircleExclamation,
  faCircleInfo,
} from "@fortawesome/free-solid-svg-icons";
import { useWrite } from "../../api/money";
import type { FileMeta, RequestDetail } from "../../api/requests";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { FilePicker } from "../../ui/FilePicker";
import { Icon } from "../../ui/Icon";
import { useToast } from "../../ui/Toast";
import { useErrorToast } from "../common";

/** Demo `A.deliver`. */
export function DeliverDialog({
  open,
  q,
  onClose,
}: {
  open: boolean;
  q: RequestDetail;
  onClose: () => void;
}) {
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
    if (!text.trim())
      return toast("Teslim açıklamasını yazın", faCircleExclamation);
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
      title="Teslim et"
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Vazgeç</Button>
          <Button
            variant="pri"
            disabled={w.pending || uploading}
            onClick={submit}
          >
            Teslim et
          </Button>
        </>
      }
    >
      <label className="fld">
        Teslim açıklaması
        <textarea
          aria-label="Teslim açıklaması"
          required
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder="Ne yapıldı, nasıl kontrol edilir?"
        />
      </label>
      <FilePicker
        clientId={q.client_id}
        files={files}
        onChange={setFiles}
        onBusy={setUploading}
        hint="Önce ve sonra ekran görüntüleri gibi."
      />
      <p className="note">
        <Icon icon={faCircleInfo} />
        <span>
          Talebi açan kişi onaylar ya da revizyon ister. Süresinde yanıt
          gelmezse kendiliğinden tamamlanır.
        </span>
      </p>
    </Dialog>
  );
}
