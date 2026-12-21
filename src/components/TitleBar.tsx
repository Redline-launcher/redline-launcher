import { getCurrentWindow } from "@tauri-apps/api/window";
import { LayoutGrid, Minus, Settings as SettingsIcon, Square, Star, X, Zap } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import redlineIcon from "../assets/redline-icon.png";
import { useStore } from "../lib/store";
import type { View } from "../lib/types";

// Guarded so the UI can also render outside the Tauri shell (browser preview).
const win =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window
    ? getCurrentWindow()
    : null;

const NAV: Array<{ view: View; label: string; icon: LucideIcon }> = [
  { view: "library", label: "Library", icon: LayoutGrid },
  { view: "favorites", label: "Favorites", icon: Star },
  { view: "optimizer", label: "Optimizer", icon: Zap },
  { view: "settings", label: "Settings", icon: SettingsIcon },
];

export default function TitleBar() {
  const view = useStore((s) => s.view);
  const setView = useStore((s) => s.setView);

  return (
    <header
      data-tauri-drag-region
      className="flex h-14 shrink-0 select-none items-center gap-4 border-b border-white/[0.06] px-5"
    >
      <div data-tauri-drag-region className="flex items-center gap-2.5">
        <img src={redlineIcon} alt="" className="h-4 w-4 rounded" />
        <span
          data-tauri-drag-region
          className="text-[11px] font-bold tracking-[0.22em] text-white"
        >
          REDLINE
        </span>
      </div>

      <div className="h-5 w-px bg-white/[0.08]" />

      <nav className="flex items-center gap-0.5" aria-label="Main">
        {NAV.map(({ view: target, label, icon: Icon }) => {
          const active = view === target;
          return (
            <button
              key={target}
              type="button"
              onClick={() => setView(target)}
              aria-label={label}
              title={label}
              aria-current={active ? "page" : undefined}
              className={`flex h-8 w-8 items-center justify-center rounded-lg transition ${
                active
                  ? "bg-white/[0.1] text-white"
                  : "text-white/30 hover:bg-white/[0.05] hover:text-white/80"
              }`}
            >
              <Icon size={15} />
            </button>
          );
        })}
      </nav>

      <div className="flex-1" data-tauri-drag-region />

      <div className="flex items-center gap-3">
        <span className="numeric hidden text-[9px] uppercase tracking-[0.14em] text-white/25 sm:block">
          Boost profile · Ready
        </span>
        <div className="flex items-center">
          <button
            type="button"
            aria-label="Minimize"
            onClick={() => void win?.minimize()}
            className="flex h-8 w-9 items-center justify-center rounded-md text-white/40 transition hover:bg-white/[0.07] hover:text-white"
          >
            <Minus size={13} />
          </button>
          <button
            type="button"
            aria-label="Toggle maximize"
            onClick={() => void win?.toggleMaximize()}
            className="flex h-8 w-9 items-center justify-center rounded-md text-white/40 transition hover:bg-white/[0.07] hover:text-white"
          >
            <Square size={10} />
          </button>
          <button
            type="button"
            aria-label="Close"
            onClick={() => void win?.close()}
            className="flex h-8 w-9 items-center justify-center rounded-md text-white/40 transition hover:bg-[#2a1113] hover:text-[#ff9b9b]"
          >
            <X size={14} />
          </button>
        </div>
      </div>
    </header>
  );
}
