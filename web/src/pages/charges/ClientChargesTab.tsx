import { useState } from "react";
import { faPlus } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useCharges, type Charge } from "../../api/money";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { Card, roleOf } from "../common";
import { ChargeDialog } from "./ChargeDialog";
import { ChargesTable } from "./ChargesTable";
import { NewChargeDialog } from "./NewChargeDialog";
import { PayDialog } from "./PayDialog";
import { t } from "../../i18n";

/** Client page "Borç ve ödemeler" tab. */
export function ClientChargesTab({ me, clientId }: { me: Me; clientId: string }) {
  const admin = roleOf(me) === "admin";
  const { data } = useCharges({ status: "all", client_id: clientId });
  const [open, setOpen] = useState<string | null>(null);
  const [paying, setPaying] = useState<Charge | null>(null);
  const [adding, setAdding] = useState(false);
  return (
    <>
      <Card>
        <ChargesTable list={data?.rows ?? []} showClient={false} onOpen={(c) => setOpen(c.id)} onPay={admin ? setPaying : undefined} />
      </Card>
      {admin && (
        <p className="below">
          <Button onClick={() => setAdding(true)}>
            <Icon icon={faPlus} />
            {t("charge.addManual")}
          </Button>
        </p>
      )}
      <ChargeDialog me={me} id={open} onClose={() => setOpen(null)} />
      {admin && (
        <>
          <PayDialog open={!!paying} charge={paying} onClose={() => setPaying(null)} />
          <NewChargeDialog open={adding} onClose={() => setAdding(false)} clientId={clientId} />
        </>
      )}
    </>
  );
}

/** Client page header t("today.enterPayment"): pick one of this client's open charges. */
export function ClientPayButton({ clientId }: { clientId: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button variant="pri" onClick={() => setOpen(true)}>
        <Icon icon={faPlus} />
        {t("today.enterPayment")}
      </Button>
      <PayDialog open={open} clientId={clientId} onClose={() => setOpen(false)} />
    </>
  );
}
