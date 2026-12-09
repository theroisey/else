import type { Me } from "../../api/client";
import { Card, Head } from "../common";
import { FilesTable } from "./FilesTable";

/** Demo `P.files` (client role). */
export function FilesPage({ me }: { me: Me }) {
  const clientId = me.view_as?.client_id ?? me.client_id ?? "";
  return (
    <>
      <Head title="Dosyalar" sub="Taleplerde paylaşılan dosyalar burada kendiliğinden toplanır." />
      <Card>
        <FilesTable clientId={clientId} />
      </Card>
    </>
  );
}
