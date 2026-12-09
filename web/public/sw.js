/* Else service worker: shows web push notifications. Payloads carry only a request
   number, an event kind and a link; never titles or text. */
const LABELS = {
  created: "Yeni talep",
  message: "Yeni mesaj",
  delivered: "Teslim edildi",
  approved: "Onaylandı",
  revision: "Revizyon istendi",
  assigned: "Size atandı",
};

self.addEventListener("push", (event) => {
  let data = {};
  try {
    data = event.data ? event.data.json() : {};
  } catch {
    data = {};
  }
  const body = data.n ? `#${data.n} · ${LABELS[data.k] || "Talep"}` : "Yeni bildirim";
  event.waitUntil(
    self.registration.showNotification("Else", {
      body,
      tag: data.u || "else",
      data: {
        u: typeof data.u === "string" && data.u.startsWith("/") ? data.u : "/requests",
      },
    }),
  );
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const url = new URL(event.notification.data?.u || "/requests", self.location.origin).href;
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
