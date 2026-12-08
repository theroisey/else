import { useEffect } from "react";

/**
 * The splash markup is static in index.html so it shows before JS loads.
 * This hides it after the demo's 1.35 s, or at once with reduced motion.
 */
export function useSplash() {
  useEffect(() => {
    const sp = document.getElementById("splash");
    if (!sp) return;
    if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) {
      sp.remove();
      return;
    }
    const t1 = setTimeout(() => {
      sp.classList.add("out");
      setTimeout(() => sp.remove(), 700);
    }, 1350);
    return () => clearTimeout(t1);
  }, []);
}
