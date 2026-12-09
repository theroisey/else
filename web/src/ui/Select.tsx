import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { faCheck, faChevronDown } from "@fortawesome/free-solid-svg-icons";
import { Icon } from "./Icon";
import { intlLocale } from "../i18n";

export type SelectOption = { value: string; label: string; disabled?: boolean };

type Props = {
  name: string;
  value: string;
  options: SelectOption[];
  onChange: (value: string) => void;
  id?: string;
  "aria-label"?: string;
};

type Pos = { left: number; minWidth: number; maxWidth: number; top?: number; bottom?: number; up: boolean };

const LIST_MAX = 300;

/** Custom listbox dropdown ported from the approved demo (`.dd`). */
export function Select({ name, value, options, onChange, id, "aria-label": ariaLabel }: Props) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const [pos, setPos] = useState<Pos | null>(null);
  const btn = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const query = useRef({ q: "", t: 0 as ReturnType<typeof setTimeout> | 0 });
  const listId = useId();
  const selectedIndex = Math.max(
    0,
    options.findIndex((o) => o.value === value),
  );
  const selected = options.find((o) => o.value === value);

  const openList = () => {
    setActive(selectedIndex);
    setOpen(true);
  };
  const close = () => {
    setOpen(false);
    setPos(null);
  };
  const pick = (i: number) => {
    const o = options[i];
    if (!o || o.disabled) return;
    close();
    btn.current?.focus();
    if (o.value !== value) onChange(o.value);
  };
  const move = (i: number) => {
    const n = options.length;
    if (!n) return;
    setActive(((i % n) + n) % n);
  };

  // Position like the demo: below the button, or above when there is not enough room.
  useLayoutEffect(() => {
    if (!open || !btn.current) return;
    const r = btn.current.getBoundingClientRect();
    const h = Math.min(list.current?.scrollHeight ?? LIST_MAX, LIST_MAX);
    const below = window.innerHeight - r.bottom;
    const width = Math.max(r.width, list.current?.offsetWidth ?? 0);
    const left = Math.max(8, Math.min(r.left, window.innerWidth - width - 8));
    const base = { left, minWidth: r.width, maxWidth: window.innerWidth - 16 };
    if (below < h + 14 && r.top > below) setPos({ ...base, bottom: window.innerHeight - r.top + 6, up: true });
    else setPos({ ...base, top: r.bottom + 6, up: false });
  }, [open]);

  useEffect(() => {
    if (!open) return;
    // Scroll only the list: scrollIntoView would also scroll the dialog, and any outside scroll closes the list.
    const l = list.current;
    const el = l?.children[active] as HTMLElement | undefined;
    if (!l || !el) return;
    if (el.offsetTop < l.scrollTop) l.scrollTop = el.offsetTop;
    else if (el.offsetTop + el.offsetHeight > l.scrollTop + l.clientHeight) l.scrollTop = el.offsetTop + el.offsetHeight - l.clientHeight;
  }, [open, active]);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      const t = e.target as Node;
      if (!btn.current?.contains(t) && !list.current?.contains(t)) close();
    };
    const onScroll = (e: Event) => {
      if (e.target !== list.current) close();
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("scroll", onScroll, true);
    window.addEventListener("resize", close);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("scroll", onScroll, true);
      window.removeEventListener("resize", close);
    };
  }, [open]);

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (!open) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) {
        e.preventDefault();
        openList();
      }
      return;
    }
    const n = options.length;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      move(active + 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      move(active - 1);
    } else if (e.key === "Home") {
      e.preventDefault();
      move(0);
    } else if (e.key === "End") {
      e.preventDefault();
      move(n - 1);
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      pick(active);
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === "Tab") {
      close();
    } else if (e.key.length === 1) {
      const qs = query.current;
      if (qs.t) clearTimeout(qs.t);
      qs.q += e.key.toLocaleLowerCase(intlLocale());
      qs.t = setTimeout(() => {
        qs.q = "";
      }, 700);
      const i = options.findIndex((o) => o.label.toLocaleLowerCase(intlLocale()).startsWith(qs.q));
      if (i >= 0) move(i);
    }
  };

  const host = (btn.current?.closest("dialog") as HTMLElement | null) ?? document.body;

  return (
    <span className={`dd${open ? " open" : ""}`}>
      <button
        ref={btn}
        id={id}
        type="button"
        className="dd-btn"
        name={name}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-label={ariaLabel}
        onClick={() => (open ? close() : openList())}
        onKeyDown={onKeyDown}
      >
        <span className="dd-v">{selected?.label ?? ""}</span>
        <Icon icon={faChevronDown} />
      </button>
      {open &&
        createPortal(
          <div
            ref={list}
            id={listId}
            role="listbox"
            className={`dd-list${pos?.up ? " up" : ""}`}
            style={
              pos
                ? { left: pos.left, top: pos.top, bottom: pos.bottom, minWidth: pos.minWidth, maxWidth: pos.maxWidth }
                : { visibility: "hidden" }
            }
          >
            {options.map((o, i) => {
              const isSel = o.value === value;
              return (
                <div
                  key={o.value}
                  role="option"
                  aria-selected={isSel}
                  aria-disabled={o.disabled || undefined}
                  className={`dd-opt${i === active ? " hi" : ""}${isSel ? " sel" : ""}`}
                  onMouseEnter={() => setActive(i)}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => pick(i)}
                >
                  <span>{o.label}</span>
                  <Icon icon={faCheck} />
                </div>
              );
            })}
          </div>,
          host,
        )}
    </span>
  );
}
