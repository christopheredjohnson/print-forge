import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { cssFamily, fontFamily, FONTS } from "../model/fonts";

/** A select-only combobox listing the catalog fonts, each name drawn in its
 * own face (native <select> options can't be styled per option). */
export function FontPicker({ id, value, disabled, onChange }: { id: string; value: string; disabled?: boolean; onChange: (id: string) => void }) {
  const [open, setOpen] = useState(false);
  const selectedIndex = FONTS.findIndex((f) => f.id === value);
  const [active, setActive] = useState(Math.max(0, selectedIndex));
  const root = useRef<HTMLDivElement>(null);
  const current = fontFamily(value);

  useEffect(() => {
    if (!open) return;
    const onPointer = (e: PointerEvent) => !root.current?.contains(e.target as Node) && setOpen(false);
    document.addEventListener("pointerdown", onPointer);
    return () => document.removeEventListener("pointerdown", onPointer);
  }, [open]);

  useEffect(() => {
    if (open) root.current?.querySelector(`#${id}-opt-${active}`)?.scrollIntoView({ block: "nearest" });
  }, [open, active, id]);

  const show = () => {
    setActive(Math.max(0, selectedIndex));
    setOpen(true);
  };
  const choose = (index: number) => {
    setOpen(false);
    if (FONTS[index].id !== value) onChange(FONTS[index].id);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLButtonElement>) => {
    const last = FONTS.length - 1;
    const moves: Record<string, number> = { ArrowDown: active + 1, ArrowUp: active - 1, Home: 0, End: last };
    let handled = true;
    if (e.key in moves) {
      if (open) setActive(Math.max(0, Math.min(last, moves[e.key])));
      else show();
    } else if (e.key === "Enter" || e.key === " ") {
      if (open) choose(active);
      else show();
    } else if (e.key === "Escape" && open) {
      setOpen(false);
    } else if (e.key === "Tab" && open) {
      setOpen(false);
      handled = false;
    } else {
      handled = false;
    }
    // Keep the editor's own shortcuts (arrows nudge, Escape deselects) off the canvas.
    if (handled) {
      e.preventDefault();
      e.stopPropagation();
    }
  };

  return (
    <div className="font-picker" ref={root}>
      <button
        id={id}
        type="button"
        role="combobox"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={`${id}-list`}
        aria-activedescendant={open ? `${id}-opt-${active}` : undefined}
        disabled={disabled}
        onClick={() => (open ? setOpen(false) : show())}
        onKeyDown={onKeyDown}
        style={{ fontFamily: cssFamily(value) }}
      >
        {current?.name ?? `Unavailable font (${value})`}
      </button>
      {open && (
        <ul id={`${id}-list`} role="listbox" aria-label="Font">
          {FONTS.map((font, i) => (
            <li
              key={font.id}
              id={`${id}-opt-${i}`}
              role="option"
              aria-selected={font.id === value}
              className={i === active ? "active" : undefined}
              style={{ fontFamily: cssFamily(font.id) }}
              onPointerEnter={() => setActive(i)}
              onClick={() => choose(i)}
            >
              {font.name}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
