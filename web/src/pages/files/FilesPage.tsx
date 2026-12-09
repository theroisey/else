import type { Me } from "../../api/client";
import { Card, Head } from "../common";
import { FilesTable } from "./FilesTable";
import { t } from "../../i18n";

/** Demo `P.files` (client role). */
export function FilesPage({ me }: { me: Me }) {
  const clientId = me.view_as?.client_id ?? me.client_id ?? "";
  return (
    <>
      <Head title={t("nav.files")} sub={t("file.lead")} />
      <Card>
        <FilesTable clientId={clientId} />
      </Card>
    </>
  );
}
