import { useEffect, useState } from "react";
import { useWrite } from "../../api/money";
import { useRequestTargets, type RequestDetail } from "../../api/requests";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Choice } from "../../ui/Form";
import { useToast } from "../../ui/Toast";
import { useErrorToast } from "../common";
import { t } from "../../i18n";

/** Demo `A.transfer`, with an explicit partner choice for a dev request. */
export function TransferDialog({ open, q, onClose }: { open: boolean; q: RequestDetail; onClose: () => void }) {
  const toPartner = q.target === "dev";
  const { data: targets = [] } = useRequestTargets(open && toPartner ? q.client_id : "");
  const [partner, setPartner] = useState("");
  const w = useWrite<object, RequestDetail>("POST");
  const toast = useToast();
  const fail = useErrorToast();
  const freshId = w.fresh;
  useEffect(() => {
    if (open) freshId();
  }, [open, freshId]);
  const chosen = targets.some((p) => p.id === partner) ? partner : (targets[0]?.id ?? "");
  const submit = async () => {
    try {
      await w.run(`/api/requests/${q.id}/handover`, toPartner ? { partner_id: chosen } : {});
      onClose();
      toast(t("req.transferred"));
    } catch (e) {
      fail(e);
    }
  };
  return (
    <Dialog
      open={open}
      title={toPartner ? t("req.toPartner") : t("req.toDev")}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="pri" disabled={w.pending || (toPartner && !chosen)} onClick={submit}>
            {t("req.transfer")}
          </Button>
        </>
      }
    >
      {toPartner ? (
        targets.length ? (
          <Choice
            label={t("role.partner")}
            name="partner"
            value={chosen}
            onChange={setPartner}
            options={targets.map((p) => [p.id, p.name] as [string, string])}
          />
        ) : (
          <p className="note">{t("req.noPartner")}</p>
        )
      ) : (
        <p className="note">{t("req.toDevNote")}</p>
      )}
    </Dialog>
  );
}
