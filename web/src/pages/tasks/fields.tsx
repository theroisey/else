import { useEffect } from "react";
import type { Me } from "../../api/client";
import { useClients } from "../../api/money";
import { useAssignees } from "../../api/work";
import { SelectField } from "../../ui/Form";
import { short } from "../common";
import { t } from "../../i18n";

/** "Kime": admins and partners for an admin, only the caller for a partner. */
export function AssigneeField({ me, value, onChange }: { me: Me; value: string; onChange: (v: string) => void }) {
  const { data: people = [] } = useAssignees();
  useEffect(() => {
    if (people.length && !people.some((p) => p.id === value)) onChange(people.find((p) => p.id === me.id)?.id ?? people[0].id);
  }, [people, value, me.id, onChange]);
  return (
    <SelectField
      label={t("req.to")}
      name="a"
      value={value}
      onChange={onChange}
      options={people.map((p) => ({ value: p.id, label: p.name }))}
    />
  );
}

/** "Müşteri": optional, only clients the caller sees and that are not archived. */
export function ClientField({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const { data: clients = [] } = useClients();
  return (
    <SelectField
      label={t("role.client")}
      name="c"
      value={value}
      onChange={onChange}
      options={[
        { value: "", label: t("common.none") },
        ...clients.filter((c) => !c.archived).map((c) => ({ value: c.id, label: short(c.name) })),
      ]}
    />
  );
}

export const addDays = (iso: string, n: number) => {
  const [y, m, d] = iso.split("-").map(Number);
  const x = new Date(Date.UTC(y, m - 1, d + n));
  return x.toISOString().slice(0, 10);
};
