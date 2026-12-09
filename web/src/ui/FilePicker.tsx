import { useId, useRef, useState } from "react";
import { faCircleExclamation, faPaperclip, faXmark } from "@fortawesome/free-solid-svg-icons";
import { MAX_FILE, uploadFile, type FileMeta } from "../api/requests";
import { errorText, t } from "../i18n";
import { ApiError } from "../api/client";
import { FileChip } from "./FileChips";
import { Icon } from "./Icon";
import { useToast } from "./Toast";

/**
 * "Dosya ekle": uploads each picked file at once and lists the uploaded ones as chips.
 * Files over 25 MB are refused here, before any upload.
 */
export function FilePicker({
  clientId,
  files,
  onChange,
  onBusy,
  hint,
  compact = false,
}: {
  compact?: boolean;
  clientId: string;
  files: FileMeta[];
  onChange: (files: FileMeta[]) => void;
  onBusy?: (busy: boolean) => void;
  hint?: string;
}) {
  const id = useId();
  const toast = useToast();
  const [busy, setBusy] = useState(0);
  // Uploads finish out of order and across renders: always add to the latest list, and drop
  // results for a client that is no longer selected (files are staged for one client).
  const current = useRef({ files, clientId });
  current.current = { files, clientId };
  const inFlight = useRef(0);
  const pick = async (list: FileList | null) => {
    const forClient = clientId;
    for (const f of [...(list ?? [])]) {
      if (f.size > MAX_FILE) {
        toast(errorText("file_too_large"), faCircleExclamation);
        continue;
      }
      inFlight.current += 1;
      setBusy(inFlight.current);
      onBusy?.(true);
      try {
        const meta = await uploadFile(f, forClient);
        if (current.current.clientId === forClient) {
          const next = [...current.current.files, meta];
          current.current = { ...current.current, files: next };
          onChange(next);
        }
      } catch (e) {
        toast(errorText(e instanceof ApiError ? e.code : "internal"), faCircleExclamation);
      } finally {
        inFlight.current -= 1;
        setBusy(inFlight.current);
        if (inFlight.current === 0) onBusy?.(false);
      }
    }
  };
  const chips = files.length > 0 && (
    <div className="files">
      {files.map((f) => (
        <span key={f.id} className="file-wrap">
          <FileChip file={f} link={false} />
          <button
            type="button"
            className="file-x"
            aria-label={t("file.remove", { name: f.name })}
            onClick={() => onChange(files.filter((x) => x.id !== f.id))}
          >
            <Icon icon={faXmark} />
          </button>
        </span>
      ))}
    </div>
  );
  const input = (
    <input
      id={id}
      type="file"
      multiple
      hidden={compact}
      aria-label={t("file.add")}
      onChange={(e) => {
        void pick(e.target.files);
        e.target.value = "";
      }}
    />
  );
  if (compact) {
    // The compose box's ghost button (demo `.compose .cr`).
    return (
      <>
        <label className="btn sm ghost" style={{ cursor: "pointer" }}>
          <Icon icon={faPaperclip} />
          <span>{busy ? t("file.uploading") : files.length ? t("file.count", { n: files.length }) : t("file.add")}</span>
          {input}
        </label>
        {chips}
      </>
    );
  }
  return (
    <div className="fld">
      <label htmlFor={id}>{busy ? t("file.uploadingAll") : t("nav.files")}</label>
      {input}
      {hint && <span className="h">{hint}</span>}
      {chips}
    </div>
  );
}
