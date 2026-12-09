/* Else service worker: shows web push notifications. Payloads carry only a request
   number (absent for reminders), an event kind and a link; never titles or text. */
/* Labels per recipient locale (payload `l`); an unknown locale falls back to Turkish.
   `request` follows a number when the kind is unknown; `other` stands alone. */
const LABELS = {
  tr: {
    created: "Yeni talep",
    message: "Yeni mesaj",
    delivered: "Teslim edildi",
    approved: "Onaylandı",
    revision: "Revizyon istendi",
    assigned: "Size atandı",
    handover: "Devredildi",
    reminder: "Hatırlatıcı",
    request: "Talep",
    other: "Yeni bildirim",
  },
  en: {
    created: "New request",
    message: "New message",
    delivered: "Delivered",
    approved: "Approved",
    revision: "Revision requested",
    assigned: "Assigned to you",
    handover: "Handed over",
    reminder: "Reminder",
    request: "Request",
    other: "New notification",
  },
  ro: {
    created: "Solicitare nouă",
    message: "Mesaj nou",
    delivered: "Livrat",
    approved: "Aprobat",
    revision: "Revizie solicitată",
    assigned: "Alocat dvs.",
    handover: "Predat",
    reminder: "Memento",
    request: "Solicitare",
    other: "Notificare nouă",
  },
  de: {
    created: "Neue Anfrage",
    message: "Neue Nachricht",
    delivered: "Geliefert",
    approved: "Freigegeben",
    revision: "Überarbeitung angefordert",
    assigned: "Ihnen zugewiesen",
    handover: "Übergeben",
    reminder: "Erinnerung",
    request: "Anfrage",
    other: "Neue Benachrichtigung",
  },
  fr: {
    created: "Nouvelle demande",
    message: "Nouveau message",
    delivered: "Livré",
    approved: "Approuvé",
    revision: "Révision demandée",
    assigned: "Assigné à vous",
    handover: "Transféré",
    reminder: "Rappel",
    request: "Demande",
    other: "Nouvelle notification",
  },
};

/** A path on this origin, else the requests list: links never leave the app. */
const safePath = (u) => {
  if (typeof u !== "string" || !u.startsWith("/") || u.startsWith("//") || u.startsWith("/\\")) return "/requests";
  try {
    const url = new URL(u, self.location.origin);
    return url.origin === self.location.origin ? url.pathname + url.search : "/requests";
  } catch {
    return "/requests";
  }
};

self.addEventListener("push", (event) => {
  let data = {};
  try {
    data = event.data ? event.data.json() : {};
  } catch {
    data = {};
  }
  const L = Object.prototype.hasOwnProperty.call(LABELS, data.l) ? LABELS[data.l] : LABELS.tr;
  const label = typeof data.k === "string" && Object.prototype.hasOwnProperty.call(L, data.k) ? L[data.k] : null;
  const body = data.n ? `#${data.n} · ${label || L.request}` : label || L.other;
  event.waitUntil(
    self.registration.showNotification("Else", {
      body,
      tag: safePath(data.u),
      data: { u: safePath(data.u) },
    }),
  );
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const url = new URL(safePath(event.notification.data?.u), self.location.origin).href;
  event.waitUntil(
    self.clients.matchAll({ type: "window", includeUncontrolled: true }).then((list) => {
      for (const c of list) {
        if (c.url.startsWith(self.location.origin) && "focus" in c) {
          return c.focus().then((w) => (w && "navigate" in w ? w.navigate(url) : w));
        }
      }
      return self.clients.openWindow(url);
    }),
  );
});
