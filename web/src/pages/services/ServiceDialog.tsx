import { useEffect, useState } from "react";
import { faCircleExclamation, faCircleInfo, faPause, faPlay } from "@fortawesome/free-solid-svg-icons";
import { useService, useWrite, type Service } from "../../api/money";
import { exponentOf, formatMinor, parseMinor, parseShare } from "../../money";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { useLast } from "../../ui/useLast";
import { MoneyField, TextField } from "../../ui/Form";
import { Icon } from "../../ui/Icon";
import { useToast } from "../../ui/Toast";
import { addMonths, Cav, fd, monthStart, todayIso, useErrorToast } from "../common";
import { t } from "../../i18n";

/** Demo `A.svc`: price history, a new price from a month's 1st, pause, resume and end. */
export function ServiceDialog({ id, onClose }: { id: string | null; onClose: () => void }) {
  const { data } = useService(id);
  // Open only once this id has loaded; keep the last service while the dialog animates closed.
  const live = id && data?.id === id ? data : null;
  const s = useLast(live);
  const toast = useToast();
  const fail = useErrorToast();
  const price = useWrite<object, Service>("POST");
  const status = useWrite<object, Service>("POST");
  const naming = useWrite<object, Service>("POST");
  const [name, setName] = useState("");
  const [amount, setAmount] = useState("");
  const [from, setFrom] = useState(addMonths(todayIso(), 1));
  const [share, setShare] = useState("");
  const fresh = price.fresh;
  const freshStatus = status.fresh;
  const freshName = naming.fresh;
  useEffect(() => {
    if (id) {
      fresh();
      freshStatus();
      freshName();
      setAmount("");
      setShare("");
    }
  }, [id, fresh, freshStatus, freshName]);
  // The field follows the loaded name (on open and after a save).
  useEffect(() => {
    if (live) setName(live.name);
  }, [live?.id, live?.name]);
  if (!s)
    return (
      <Dialog open={false} title="" onClose={onClose}>
        {null}
      </Dialog>
    );
  const cur = s.current;
  const exp = exponentOf(cur.currency);
  const hasPartner = !!cur.partner_id;

  const savePrice = async () => {
    const a = parseMinor(amount, exp);
    if (a == null) return toast(t("service.newAmountRequired"), faCircleExclamation);
    const sh = hasPartner && share.trim() ? parseShare(share, exp) : undefined;
    if (sh === null || (sh !== undefined && sh > a)) return toast(t("service.shareExceeds"), faCircleExclamation);
    try {
      await price.run(`/api/services/${s.id}/terms`, {
        effective_from: s.frequency === "monthly" ? monthStart(from) : from,
        amount: Number(a),
        ...(sh !== undefined ? { partner_share: Number(sh) } : {}),
      });
      onClose();
      toast(t("service.priceSaved"));
    } catch (e) {
      fail(e);
    }
  };
  const nameChanged = name.trim() !== "" && name.trim() !== s.name;
  const saveName = async () => {
    if (!nameChanged || naming.pending) return;
    try {
      await naming.run(`/api/services/${s.id}/name`, { name: name.trim() });
      toast(t("service.nameSaved"));
    } catch (e) {
      fail(e);
    }
  };
  const setStatus = async (next: "active" | "paused" | "ended", text: string) => {
    if (status.pending) return;
    try {
      await status.run(`/api/services/${s.id}/status`, { status: next });
      onClose();
      toast(text, next === "paused" ? faPause : next === "active" ? faPlay : undefined);
    } catch (e) {
      fail(e);
    }
  };

  const summary = `${formatMinor(cur.amount, cur.currency)}${s.frequency === "monthly" ? " / ay" : ""}${
    hasPartner
      ? ` · ${t("service.partnerShareOf", { name: cur.partner_name ?? "", amount: formatMinor(cur.partner_share ?? 0, cur.currency) })}`
      : ""
  }`;
  return (
    <Dialog
      open={!!live}
      title={s.name}
      onClose={onClose}
      footer={
        <>
          {s.status === "active" && (
            <>
              <Button
                variant="ghost"
                className="danger"
                disabled={status.pending}
                onClick={() => setStatus("ended", t("act.service.ended"))}
              >
                {t("service.end")}
              </Button>
              <Button disabled={status.pending} onClick={() => setStatus("paused", t("service.pausedToast"))}>
                <Icon icon={faPause} />
                {t("service.pause")}
              </Button>
            </>
          )}
          {s.status === "paused" && (
            <Button disabled={status.pending} onClick={() => setStatus("active", t("service.resumedToast"))}>
              <Icon icon={faPlay} />
              {t("service.resume")}
            </Button>
          )}
          {s.status !== "ended" && (
            <Button variant="pri" disabled={price.pending} onClick={savePrice}>
              {t("service.savePrice")}
            </Button>
          )}
        </>
      }
    >
      <div className="subj">
        <Cav name={s.client_name} />
        <div className="subj-t">
          <div className="t">{s.client_name}</div>
          <div className="d">{summary}</div>
        </div>
      </div>
      {s.status !== "ended" && (
        <div className="rename">
          <TextField label={t("service.name")} value={name} onChange={setName} maxLength={100} hint={t("service.nameNote")} />
          <Button disabled={!nameChanged || naming.pending} onClick={saveName}>
            {t("service.saveName")}
          </Button>
        </div>
      )}
      <div className="card flat">
        <header className="ch">
          <h2>{t("service.priceHistory")}</h2>
        </header>
        <ul className="rows">
          {(s.terms ?? []).map((h) => (
            <li key={h.effective_from}>
              <span className="muted strong">{t("service.asOf", { date: fd(h.effective_from) })}</span>
              <b className="num">
                {formatMinor(h.amount, h.currency)}
                {h.partner_id ? <span className="muted strong"> · pay {formatMinor(h.partner_share ?? 0, h.currency)}</span> : null}
              </b>
            </li>
          ))}
        </ul>
      </div>
      {s.status !== "ended" && (
        <>
          <div className="grid2">
            <MoneyField label={t("service.newAmount")} value={amount} onChange={setAmount} />
            <TextField label={t("service.effective")} type="date" value={from} onChange={setFrom} min={todayIso()} />
            {hasPartner && <MoneyField label={t("service.newShare")} value={share} onChange={setShare} />}
          </div>
          <p className="note">
            <Icon icon={faCircleInfo} />
            <span>{t("service.priceNote")}</span>
          </p>
        </>
      )}
    </Dialog>
  );
}
