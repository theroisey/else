import type { Page } from "@playwright/test";

export type ContrastFailure = { what: string; ratio: number; need: number };

/**
 * Walks visible text and icons and checks WCAG contrast against the nearest opaque
 * background (alpha-blended up the tree). Text ≥ 4.5, icons ≥ 3. Disabled controls
 * and aria-hidden decoration are exempt for text; inline icons are always checked.
 */
export async function contrastFailures(page: Page): Promise<ContrastFailure[]> {
  await settledAnimations(page);
  return page.evaluate(() => {
    const ctx = document.createElement("canvas").getContext("2d", { willReadFrequently: true })!;
    const rgba = (css: string): [number, number, number, number] => {
      ctx.clearRect(0, 0, 1, 1);
      ctx.fillStyle = "#000";
      ctx.fillStyle = css;
      ctx.fillRect(0, 0, 1, 1);
      const d = ctx.getImageData(0, 0, 1, 1).data;
      return [d[0], d[1], d[2], d[3] / 255];
    };
    const over = (top: number[], bottom: number[]) => {
      const a = top[3];
      return [0, 1, 2].map((i) => top[i] * a + bottom[i] * (1 - a)).concat(1);
    };
    const bgOf = (el: Element | null): number[] => {
      const layers: number[][] = [];
      for (let e = el; e; e = e.parentElement) {
        const c = rgba(getComputedStyle(e).backgroundColor);
        if (c[3] > 0) layers.push(c);
        if (c[3] >= 1) break;
      }
      let base = [255, 255, 255, 1];
      for (let i = layers.length - 1; i >= 0; i--) base = over(layers[i], base);
      return base;
    };
    const lum = (c: number[]) => {
      const f = (v: number) => {
        const s = v / 255;
        return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
      };
      return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]);
    };
    const ratio = (a: number[], b: number[]) => {
      const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
      return (x + 0.05) / (y + 0.05);
    };
    const visible = (el: Element) => {
      const r = el.getBoundingClientRect();
      if (r.width === 0 || r.height === 0) return false;
      for (let e: Element | null = el; e; e = e.parentElement) {
        const s = getComputedStyle(e);
        if (s.visibility === "hidden" || s.display === "none" || parseFloat(s.opacity) < 0.99) return false;
      }
      return true;
    };
    const label = (el: Element) =>
      `${el.tagName.toLowerCase()}.${[...el.classList].join(".")} "${(el.textContent ?? "").trim().slice(0, 30)}"`;
    const out: { what: string; ratio: number; need: number }[] = [];

    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    const seen = new Set<Element>();
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const el = n.parentElement;
      if (!el || seen.has(el) || !(n.textContent ?? "").trim()) continue;
      seen.add(el);
      if (el.closest("[aria-hidden=true], script, style, :disabled, [aria-disabled=true]")) continue;
      if (!visible(el)) continue;
      const fg = rgba(getComputedStyle(el).color);
      const bg = bgOf(el);
      const r = ratio(over(fg, bg), bg);
      if (r < 4.5) out.push({ what: label(el), ratio: +r.toFixed(2), need: 4.5 });
    }
    for (const svg of document.querySelectorAll("i > svg")) {
      if (!visible(svg) || svg.closest(":disabled")) continue;
      const fg = rgba(getComputedStyle(svg).color);
      const bg = bgOf(svg);
      const r = ratio(over(fg, bg), bg);
      if (r < 3) out.push({ what: `icon in ${label(svg.parentElement!.parentElement!)}`, ratio: +r.toFixed(2), need: 3 });
    }
    return out;
  });
}

/**
 * Waits until every finite CSS transition and animation has finished, so colors are read
 * at their end values. A theme switch starts .35–.4 s color transitions; a fixed sleep
 * raced them on a busy machine and read a half-blended color.
 */
export async function settledAnimations(page: Page) {
  await page.evaluate(async () => {
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    for (let i = 0; i < 5; i++) {
      const running = document
        .getAnimations()
        .filter((a) => a.playState !== "finished" && a.effect?.getComputedTiming().iterations !== Infinity);
      if (!running.length) return;
      await Promise.all(running.map((a) => a.finished.catch(() => undefined)));
    }
  });
}
