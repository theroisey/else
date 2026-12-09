import type { Me } from "../../api/client";
import { Card, Head } from "../common";
import { AuditTable } from "./AuditTable";

/** Demo `P.audit`. */
export function AuditPage({ me }: { me: Me }) {
  return (
    <>
      <Head title="Değişiklik geçmişi" sub="Kim, ne zaman, neyi değiştirdi. Kayıtlar silinemez." />
      <Card>
        <AuditTable me={me} />
      </Card>
    </>
  );
}
