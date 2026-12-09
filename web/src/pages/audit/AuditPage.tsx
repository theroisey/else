import type { Me } from "../../api/client";
import { Card, Head } from "../common";
import { t } from "../../i18n";
import { AuditTable } from "./AuditTable";

/** Demo `P.audit`. */
export function AuditPage({ me }: { me: Me }) {
  return (
    <>
      <Head title={t("nav.audit")} sub={t("audit.lead")} />
      <Card>
        <AuditTable me={me} />
      </Card>
    </>
  );
}
