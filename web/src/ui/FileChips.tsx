import {
  faFileLines,
  faFilm,
  faImage,
} from "@fortawesome/free-solid-svg-icons";
import { fileSize, type FileMeta } from "../api/requests";
import { Icon } from "./Icon";

const iconOf = (mime: string) =>
  mime.startsWith("image/")
    ? faImage
    : mime.startsWith("video/")
      ? faFilm
      : faFileLines;

/** One file chip (demo `.file`); a download link when `link` is set. */
export function FileChip({
  file,
  link = true,
}: {
  file: FileMeta;
  link?: boolean;
}) {
  const body = (
    <>
      <Icon icon={iconOf(file.mime)} />
      {file.name} <span>{fileSize(file.size)}</span>
    </>
  );
  return link ? (
    <a className="file" href={`/api/files/${file.id}`} download={file.name}>
      {body}
    </a>
  ) : (
    <span className="file">{body}</span>
  );
}

/** Demo `.files` row of chips. */
export function FileChips({ files }: { files: FileMeta[] }) {
  if (!files.length) return null;
  return (
    <div className="files">
      {files.map((f) => (
        <FileChip key={f.id} file={f} />
      ))}
    </div>
  );
}
