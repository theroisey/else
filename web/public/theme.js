// Sets the theme before the app loads, without an inline script (strict CSP).
(function () {
  var t = "system";
  try {
    t = localStorage.getItem("else-theme") || "system";
  } catch (e) {}
  var dark = t === "dark" || (t === "system" && window.matchMedia && matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
})();
