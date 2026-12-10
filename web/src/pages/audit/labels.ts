import { t, type Key } from "../../i18n";

/** Every audit action the server writes, mapped to its dictionary key (`act.<action>`). */
export const ACTIONS: Record<string, Key> = {
  "auth.login": "act.auth.login",
  "auth.logout": "act.auth.logout",
  "charge.cancelled": "act.charge.cancelled",
  "charge.created": "act.charge.created",
  "charge.generated": "act.charge.generated",
  "client.archived": "act.client.archived",
  "client.created": "act.client.created",
  "client.restored": "act.client.restored",
  "client.updated": "act.client.updated",
  "expense.created": "act.expense.created",
  "expense.paid": "act.expense.paid",
  "file.uploaded": "act.file.uploaded",
  "me.updated": "act.me.updated",
  "partner_move.created": "act.partner_move.created",
  "payment.created": "act.payment.created",
  "push.subscribed": "act.push.subscribed",
  "push.unsubscribed": "act.push.unsubscribed",
  "recurring.created": "act.recurring.created",
  "recurring.paused": "act.recurring.paused",
  "recurring.resumed": "act.recurring.resumed",
  "refund.created": "act.refund.created",
  "reminder.created": "act.reminder.created",
  "reminder.done": "act.reminder.done",
  "reminder.fired": "act.reminder.fired",
  "request.approve": "act.request.approve",
  "request.assign": "act.request.assign",
  "request.auto_approved": "act.request.auto_approved",
  "request.cancel": "act.request.cancel",
  "request.created": "act.request.created",
  "request.deliver": "act.request.deliver",
  "request.handover": "act.request.handover",
  "request.messages": "act.request.messages",
  "request.revise": "act.request.revise",
  "request.status": "act.request.status",
  "service.created": "act.service.created",
  "service.ended": "act.service.ended",
  "service.paused": "act.service.paused",
  "service.renamed": "act.service.renamed",
  "service.price_changed": "act.service.price_changed",
  "service.resumed": "act.service.resumed",
  "settings.updated": "act.settings.updated",
  "task.auto_done": "act.task.auto_done",
  "task.created": "act.task.created",
  "task.done": "act.task.done",
  "task.generated": "act.task.generated",
  "task.linked": "act.task.linked",
  "task.reopened": "act.task.reopened",
  "user.activated": "act.user.activated",
  "user.disabled": "act.user.disabled",
  "user.invited": "act.user.invited",
  "user.updated": "act.user.updated",
  "view_as.started": "act.view_as.started",
  "view_as.stopped": "act.view_as.stopped",
};

/** "Talep açıldı · #1004 · Alfa": label, subject, and the client when it adds something. */
export function auditText(a: { action: string; subject: string | null; client_name: string | null }) {
  const key = ACTIONS[a.action];
  const parts = [key ? t(key) : a.action];
  if (a.subject) parts.push(a.subject);
  if (a.client_name && a.client_name !== a.subject) parts.push(a.client_name);
  return parts.join(" · ");
}
