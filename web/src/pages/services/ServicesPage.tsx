import { useState } from "react";
import { faPlus } from "@fortawesome/free-solid-svg-icons";
import type { Me } from "../../api/client";
import { useServices } from "../../api/money";
import { formatMinor } from "../../money";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { Card, fd, Head, roleOf, ServiceBadge } from "../common";
import { NewServiceDialog } from "./NewServiceDialog";
import { ServiceDialog } from "./ServiceDialog";
import { ServicesTable } from "./ServicesTable";

/** Demo `P.services`: a table for admins and partners, cards for clients. */
export function ServicesPage({ me }: { me: Me }) {
  const role = roleOf(me);
  const { data: list = [] } = useServices();
  const [adding, setAdding] = useState(false);
  const [managing, setManaging] = useState<string | null>(null);
  if (role === "client") {
    return (
      <>
        <Head title="Hizmetlerim" sub="Roisey’den aldığınız hizmetler." />
        <div className="svcs">
          {list.map((s) => (
            <div className="svc" key={s.id}>
              <div className="top2">
                <div>
                  <h3>{s.name}</h3>
                  <div className="small muted svc-since">
                    {s.frequency === "monthly" ? `${fd(s.start_date)} tarihinden beri` : `Tek seferlik · ${fd(s.start_date)}`}
                  </div>
                </div>
                <ServiceBadge status={s.status} />
              </div>
              <div className="a">
                {formatMinor(s.current.amount, s.current.currency)}
                <small>{s.frequency === "monthly" ? "/ ay" : ""}</small>
              </div>
              <div className="ft">
                <span>{s.next_charge_date && s.frequency === "monthly" ? "Sonraki borç" : "Borç tarihi"}</span>
                <b className="ink">{fd(s.next_charge_date ?? s.start_date)}</b>
              </div>
            </div>
          ))}
        </div>
      </>
    );
  }
  return (
    <>
      <Head title="Hizmetler" sub="Her hizmet aylık ya da tek seferlik borç üretir. Fiyat değişikliği geçmiş borçlara dokunmaz.">
        {role === "admin" && (
          <Button variant="pri" onClick={() => setAdding(true)}>
            <Icon icon={faPlus} />
            Yeni hizmet
          </Button>
        )}
      </Head>
      <Card>
        <ServicesTable list={list} role={role} onManage={setManaging} />
      </Card>
      {role === "admin" && (
        <>
          <NewServiceDialog open={adding} onClose={() => setAdding(false)} />
          <ServiceDialog id={managing} onClose={() => setManaging(null)} />
        </>
      )}
    </>
  );
}
