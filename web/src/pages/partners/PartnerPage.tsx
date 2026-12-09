import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import { useQueryClient } from "@tanstack/react-query";
import { faEye, faPlus } from "@fortawesome/free-solid-svg-icons";
import { api, type Me } from "../../api/client";
import { usePartner } from "../../api/money";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { Back, Head, useErrorToast } from "../common";
import { MoveDialog } from "./MoveDialog";
import { PartnerView } from "./PartnerView";
import { t } from "../../i18n";

/** Demo `P.partner`. */
export function PartnerPage(_: { me: Me }) {
  const { id = "" } = useParams();
  const { data: p } = usePartner(id);
  const [moving, setMoving] = useState(false);
  const qc = useQueryClient();
  const nav = useNavigate();
  const fail = useErrorToast();
  if (!p) return null;
  const viewAs = async () => {
    try {
      await api("POST", "/api/view-as", { user_id: p.id });
      await qc.invalidateQueries();
      nav("/");
    } catch (e) {
      fail(e);
    }
  };
  return (
    <>
      <Back to="/partners" label={t("nav.partners")} />
      <Head title={p.name} sub={p.email}>
        <Button onClick={viewAs}>
          <Icon icon={faEye} />
          {t("user.viewAs")}
        </Button>
        <Button variant="pri" onClick={() => setMoving(true)}>
          <Icon icon={faPlus} />
          {t("partner.move")}
        </Button>
      </Head>
      <PartnerView p={p} own={false} />
      <MoveDialog open={moving} partnerId={p.id} onClose={() => setMoving(false)} />
    </>
  );
}

/** Demo `P.account`: the partner's own earnings and moves. */
export function AccountPage({ me }: { me: Me }) {
  const id = me.view_as?.id ?? me.id;
  const { data: p } = usePartner(id);
  return (
    <>
      <Head title={t("nav.earnings")} sub={t("partner.accountLead")} />
      {p && <PartnerView p={p} own />}
    </>
  );
}
