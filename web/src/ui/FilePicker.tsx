import { useId, useState } from "react";
import {
  faCircleExclamation,
  faXmark,
} from "@fortawesome/free-solid-svg-icons";
import { MAX_FILE, uploadFile, type FileMeta } from "../api/requests";
import { errorText } from "../i18n";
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
}: {
  clientId: string;
  files: FileMeta[];
  onChange: (files: FileMeta[]) => void;
  onBusy?: (busy: boolean) => void;
  hint?: string;
}) {
  const id = useId();
  const toast = useToast();
  const [busy, setBusy] = useState(0);
  const pick = async (list: FileList | null) => {
    const picked = [...(list ?? [])];
    let out = files;
    for (const f of picked) {
      if (f.size > MAX_FILE) {
        toast(errorText("file_too_large"), faCircleExclamation);
        continue;
      }
      setBusy((n) => n + 1);
      onBusy?.(true);
      try {
        out = [...out, await uploadFile(f, clientId)];
        onChange(out);
      } catch (e) {
        toast(
          errorText(e instanceof ApiError ? e.code : "internal"),
          faCircleExclamation,
        );
      } finally {
        setBusy((n) => n - 1);
        onBusy?.(false);
      }
    }
  };
  return (
    <div className="fld">
      <label htmlFor={id}>{busy ? "Dosyalar · yükleniyor…" : "Dosyalar"}</label>
      <input
        id={id}
        type="file"
        multiple
        aria-label="Dosya ekle"
        onChange={(e) => {
          void pick(e.target.files);
          e.target.value = "";
        }}
      />
      {hint && <span className="h">{hint}</span>}
      {files.length > 0 && (
        <div className="files">
          {files.map((f) => (
            <span key={f.id} className="file-wrap">
              <FileChip file={f} link={false} />
              <button
                type="button"
                className="file-x"
                aria-label={`${f.name} kaldır`}
                onClick={() => onChange(files.filter((x) => x.id !== f.id))}
              >
                <Icon icon={faXmark} />
              </button>
            </span>
          ))}
        </div>
      )}
    </div>
  );
}
