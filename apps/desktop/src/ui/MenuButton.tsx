import { useEffect, useId, useRef, useState } from "react";

interface MenuItem {
  id: string;
  label: React.ReactNode;
  /** Presente quando o item é uma escolha (projetos) e não um atalho. */
  checked?: boolean;
  ariaLabel?: string;
  run: () => void;
}

/** Botão que abre uma lista. Setas, Home e End andam nos itens; Esc fecha e devolve o foco. */
export function MenuButton({ className, ariaLabel, menuLabel, items, children }: { className: string; ariaLabel?: string; menuLabel: string; items: MenuItem[]; children: React.ReactNode }) {
  const [open, setOpen] = useState(false);
  const menuId = useId();
  const rootRef = useRef<HTMLSpanElement | null>(null);
  const buttonRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const focusLastRef = useRef(false);

  const options = () => Array.from(menuRef.current?.querySelectorAll<HTMLButtonElement>("button") ?? []);

  useEffect(() => {
    if (!open) return;
    const all = options();
    (focusLastRef.current ? all[all.length - 1] : (all.find((b) => b.getAttribute("aria-checked") === "true") ?? all[0]))?.focus();
    const onPointerDown = (e: PointerEvent) => {
      if (!rootRef.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  }, [open]);

  const show = (last = false) => {
    focusLastRef.current = last;
    setOpen(true);
  };

  const onMenuKey = (e: React.KeyboardEvent) => {
    const all = options();
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    const target =
      e.key === "ArrowDown" ? (at + 1) % all.length
      : e.key === "ArrowUp" ? (at - 1 + all.length) % all.length
      : e.key === "Home" ? 0
      : e.key === "End" ? all.length - 1
      : null;
    if (target !== null) {
      e.preventDefault();
      all[target]?.focus();
    } else if (e.key === "Escape") {
      e.preventDefault();
      setOpen(false);
      buttonRef.current?.focus();
    }
  };

  return (
    <span
      className="menu"
      ref={rootRef}
      onBlur={(e) => {
        // Tab para fora fecha. Sem relatedTarget é clique em área sem foco, tratado no pointerdown.
        if (e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) setOpen(false);
      }}
    >
      <button
        type="button"
        ref={buttonRef}
        className={`${className} ${open ? "open" : ""}`}
        aria-label={ariaLabel}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        onClick={() => (open ? setOpen(false) : show())}
        onKeyDown={(e) => {
          if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
          e.preventDefault();
          show(e.key === "ArrowUp");
        }}
      >
        {children}
      </button>
      {open && (
        <div className="menu-list" role="menu" id={menuId} aria-label={menuLabel} ref={menuRef} onKeyDown={onMenuKey}>
          {items.map((item) => (
            <button
              key={item.id}
              type="button"
              tabIndex={-1}
              role={item.checked === undefined ? "menuitem" : "menuitemradio"}
              aria-checked={item.checked}
              aria-label={item.ariaLabel}
              className={item.checked ? "active" : ""}
              onClick={() => {
                setOpen(false);
                buttonRef.current?.focus();
                item.run();
              }}
            >
              {item.label}
            </button>
          ))}
        </div>
      )}
    </span>
  );
}
