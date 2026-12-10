import { useEffect } from "react";

/**
 * The splash markup is static in index.html so it shows before JS loads.
 * The logo draws in the centre, then slides left as the wordmark opens (till about 1.65 s);
 * it hides after 1.9 s, or at once with reduced motion.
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
    }, 1900);
    return () => clearTimeout(t1);
  }, []);
}
