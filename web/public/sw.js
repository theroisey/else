/* Else service worker: shows web push notifications. Payloads carry only a request
   number (absent for reminders), an event kind and a link; never titles or text. */
const LABELS = {
  created: "Yeni talep",
  message: "Yeni mesaj",
  delivered: "Teslim edildi",
  approved: "Onaylandı",
  revision: "Revizyon istendi",
  assigned: "Size atandı",
  handover: "Devredildi",
  reminder: "Hatırlatıcı",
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
  const body = data.n ? `#${data.n} · ${LABELS[data.k] || "Talep"}` : LABELS[data.k] || "Yeni bildirim";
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
