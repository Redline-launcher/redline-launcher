import { motion } from "framer-motion";
import { Library, Settings as SettingsIcon, Star, Zap } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useStore } from "../lib/store";
import type { View } from "../lib/types";

interface NavItem {
  view: View;
  label: string;
  icon: LucideIcon;
  showRunningBadge?: boolean;
}

const NAV_ITEMS: NavItem[] = [
  { view: "library", label: "Library", icon: Library, showRunningBadge: true },
  { view: "favorites", label: "Favorites", icon: Star },
  { view: "optimizer", label: "Optimizer", icon: Zap },
  { view: "settings", label: "Settings", icon: SettingsIcon },
];

export default function Sidebar() {
  const view = useStore((s) => s.view);
  const setView = useStore((s) => s.setView);
  const runningCount = useStore((s) => Object.keys(s.running).length);

  return (
    <aside className="flex w-56 shrink-0 flex-col border-r border-white/[0.06] bg-white/[0.015] px-3 py-4">
      <nav className="flex flex-col gap-1" aria-label="Main">
        {NAV_ITEMS.map(({ view: target, label, icon: Icon, showRunningBadge }) => {
          const active = view === target;
          return (
            <button
              key={target}
              type="button"
              onClick={() => setView(target)}
              aria-current={active ? "page" : undefined}
              className={`relative flex items-center gap-3 rounded-xl px-3 py-2.5 text-left text-sm transition-colors ${
                active
                  ? "text-white"
                  : "text-white/55 hover:bg-white/[0.04] hover:text-white/90"
              }`}
            >
              {active && (
                <motion.span
                  layoutId="nav-pill"
                  transition={{ type: "spring", stiffness: 420, damping: 34 }}
                  className="absolute inset-0 rounded-xl border border-white/10 bg-gradient-to-r from-[#7c5cff]/25 to-[#22d3ee]/10 shadow-[0_8px_24px_-12px_rgba(124,92,255,0.8)]"
                />
              )}
              <Icon
                size={17}
                className={`relative z-10 ${active ? "text-[#a996ff]" : ""}`}
              />
              <span className="relative z-10 flex-1 font-medium">{label}</span>
              {showRunningBadge && runningCount > 0 && (
                <span className="numeric relative z-10 flex h-5 min-w-5 items-center justify-center rounded-full bg-[#22d3ee]/20 px-1.5 text-[11px] font-semibold text-[#67e8f9]">
                  {runningCount}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="mt-auto px-3 pt-4 text-[11px] text-white/35">
        <div className="mb-1 h-px bg-white/[0.06]" />
        <span className="numeric">v0.1.0</span>
      </div>
    </aside>
  );
}
