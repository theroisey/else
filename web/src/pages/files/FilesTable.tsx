import { useNavigate } from "react-router";
import { faFolderOpen } from "@fortawesome/free-solid-svg-icons";
import { useClientFiles } from "../../api/requests";
import { Empty } from "../../ui/Empty";
import { FileChip } from "../../ui/FileChips";
import { Av, fd } from "../common";

/** Demo `filesTable`: files shared in a client's requests. */
export function FilesTable({ clientId }: { clientId: string }) {
  const { data: files } = useClientFiles(clientId);
  const nav = useNavigate();
  if (!files) return null;
  if (!files.length) return <Empty icon={faFolderOpen}>Dosya bulunmuyor.</Empty>;
  return (
    <div className="tw">
      <table className="stack">
        <thead>
          <tr>
            <th>Dosya</th>
            <th>Talep</th>
            <th>Yükleyen</th>
            <th className="num">Tarih</th>
          </tr>
        </thead>
        <tbody>
          {files.map((f) => (
            <tr key={f.id}>
              <td data-l="Dosya">
                <FileChip file={f} />
              </td>
              <td data-l="Talep">
                <button type="button" className="lnk" onClick={() => nav(`/requests/${f.request_id}`)}>
                  #{f.request_number}
                </button>
              </td>
              <td data-l="Yükleyen">
                {f.uploaded_by_name ? (
                  <span className="cellu">
                    <Av name={f.uploaded_by_name} sm />
                    {f.uploaded_by_name}
                  </span>
                ) : (
                  <span className="muted">—</span>
                )}
              </td>
              <td data-l="Tarih" className="num muted">
                {fd(f.created_at)}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
