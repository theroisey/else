-- Plan 2 (money). `generated_through` is the 'YYYY-MM' of the last period the charge
-- generator handled for a service; months up to it are never generated again.
ALTER TABLE services ADD COLUMN generated_through TEXT;
ALTER TABLE expenses ADD COLUMN note TEXT;

-- Net paid per charge: payments minus refunds.
CREATE VIEW charge_totals AS
SELECT ch.id AS charge_id,
       COALESCE((SELECT SUM(p.amount) FROM payments p WHERE p.charge_id = ch.id), 0)
     - COALESCE((SELECT SUM(r.amount) FROM refunds r JOIN payments p ON p.id = r.payment_id
                 WHERE p.charge_id = ch.id), 0) AS net_paid
FROM charges ch;

CREATE INDEX service_terms_partner ON service_terms(partner_id);
CREATE INDEX charges_due ON charges(due_date);
