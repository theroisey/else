import { useEffect, useState } from "react";
import { faCircleExclamation, faCircleInfo, faPause, faPlay } from "@fortawesome/free-solid-svg-icons";
import { useService, useWrite, type Service } from "../../api/money";
import { exponentOf, formatMinor, parseMinor, parseShare } from "../../money";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { MoneyField, TextField } from "../../ui/Form";
import { Icon } from "../../ui/Icon";
import { useToast } from "../../ui/Toast";
import { addMonths, Cav, fd, monthStart, todayIso, useErrorToast } from "../common";

/** Demo `A.svc`: price history, a new price from a month's 1st, pause, resume and end. */
export function ServiceDialog({ id, onClose }: { id: string | null; onClose: () => void }) {
  const { data: s } = useService(id);
  const toast = useToast();
  const fail = useErrorToast();
  const price = useWrite<object, Service>("POST");
  const status = useWrite<object, Service>("POST");
  const [amount, setAmount] = useState("");
  const [from, setFrom] = useState(addMonths(todayIso(), 1));
  const [share, setShare] = useState("");
  const fresh = price.fresh;
  const freshStatus = status.fresh;
  useEffect(() => {
    if (id) {
      fresh();
      freshStatus();
      setAmount("");
      setShare("");
    }
  }, [id, fresh, freshStatus]);
  if (!s) return <Dialog open={false} title="" onClose={onClose}>{null}</Dialog>;
  const cur = s.current;
  const exp = exponentOf(cur.currency);
  const hasPartner = !!cur.partner_id;

  const savePrice = async () => {
    const a = parseMinor(amount, exp);
    if (a == null) return toast("Yeni tutarı yazın", faCircleExclamation);
    const sh = hasPartner && share.trim() ? parseShare(share, exp) : undefined;
    if (sh === null || (sh !== undefined && sh > a)) return toast("Pay, tutarı aşamaz", faCircleExclamation);
    try {
      await price.run(`/api/services/${s.id}/terms`, {
        effective_from: s.frequency === "monthly" ? monthStart(from) : from,
        amount: Number(a),
        ...(sh !== undefined ? { partner_share: Number(sh) } : {}),
      });
      onClose();
      toast("Yeni fiyat kaydedildi");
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
    hasPartner ? ` · ${cur.partner_name} payı ${formatMinor(cur.partner_share ?? 0, cur.currency)}` : ""
  }`;
  return (
    <Dialog
      open={!!id}
      title={s.name}
      onClose={onClose}
      footer={
        <>
          {s.status === "active" && (
            <>
              <Button variant="ghost" className="danger" disabled={status.pending} onClick={() => setStatus("ended", "Hizmet sonlandırıldı")}>
                Sonlandır
              </Button>
              <Button disabled={status.pending} onClick={() => setStatus("paused", "Hizmet duraklatıldı; yeni borç oluşmayacak")}>
                <Icon icon={faPause} />
                Duraklat
              </Button>
            </>
          )}
          {s.status === "paused" && (
            <Button disabled={status.pending} onClick={() => setStatus("active", "Hizmet devam ediyor")}>
              <Icon icon={faPlay} />
              Devam ettir
            </Button>
          )}
          {s.status !== "ended" && (
            <Button variant="pri" disabled={price.pending} onClick={savePrice}>
              Fiyatı kaydet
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
      <div className="card flat">
        <header className="ch">
          <h2>Fiyat geçmişi</h2>
        </header>
        <ul className="rows">
          {(s.terms ?? []).map((h) => (
            <li key={h.effective_from}>
              <span className="muted strong">{fd(h.effective_from)} itibarıyla</span>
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
            <MoneyField label="Yeni tutar" value={amount} onChange={setAmount} />
            <TextField label="Geçerlilik" type="date" value={from} onChange={setFrom} min={todayIso()} />
            {hasPartner && <MoneyField label="Ortağın yeni payı" value={share} onChange={setShare} />}
          </div>
          <p className="note">
            <Icon icon={faCircleInfo} />
            <span>Geçmiş borçlar değişmez. Yeni fiyat seçilen ayın 1’inden itibaren uygulanır.</span>
          </p>
        </>
      )}
    </Dialog>
  );
}
