import { BarChart3, LayoutGrid, Settings as SettingsIcon, Star, Zap } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useStore } from "../lib/store";
import type { View } from "../lib/types";

const NAV: Array<{ view: View; label: string; icon: LucideIcon }> = [
  { view: "library", label: "Library", icon: LayoutGrid },
  { view: "favorites", label: "Favorites", icon: Star },
  { view: "stats", label: "Stats", icon: BarChart3 },
  { view: "optimizer", label: "Optimizer", icon: Zap },
  { view: "settings", label: "Settings", icon: SettingsIcon },
];

export default function NavRail() {
  const view = useStore((s) => s.view);
  const setView = useStore((s) => s.setView);
  const runningCount = useStore((s) => Object.keys(s.running).length);

  return (
    <aside className="flex w-[68px] shrink-0 flex-col items-center gap-1.5 border-r border-white/[0.06] py-4">
      <nav className="flex flex-col items-center gap-1.5" aria-label="Main">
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
              className={`relative flex h-[42px] w-[42px] items-center justify-center rounded-[11px] transition ${
                active
                  ? "bg-[#ff5d5d]/[0.12] text-[#ff5d5d]"
                  : "text-white/40 hover:bg-white/[0.05] hover:text-white"
              }`}
            >
              {active && (
                <span className="absolute -left-[13px] top-3 bottom-3 w-0.5 rounded-full bg-[#ff5d5d]" />
              )}
              <Icon size={18} />
              {target === "library" && runningCount > 0 && (
                <span className="absolute right-1.5 top-1.5 h-1.5 w-1.5 rounded-full bg-signal shadow-[0_0_8px_rgba(124,242,168,0.8)]" />
              )}
            </button>
          );
        })}
      </nav>

      <div className="mt-auto flex h-8 w-8 items-center justify-center rounded-full bg-gradient-to-br from-[#ff5d5d] to-[#ffb35c] text-[11px] font-extrabold text-[#1a0b0b]">
        R
      </div>
    </aside>
  );
}
