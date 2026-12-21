import {
  Activity,
  BarChart3,
  ChevronsLeft,
  ChevronsRight,
  Gauge,
  Home,
  LayoutGrid,
  Settings as SettingsIcon,
  Star,
  Zap,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useState } from "react";
import { useStore } from "../lib/store";
import type { View } from "../lib/types";

const STORAGE_KEY = "redline.rail.collapsed";

interface NavItem {
  view: View;
  label: string;
  icon: LucideIcon;
}

const PLAY: NavItem[] = [
  { view: "dashboard", label: "Dashboard", icon: Home },
  { view: "library", label: "Library", icon: LayoutGrid },
  { view: "favorites", label: "Favorites", icon: Star },
  { view: "stats", label: "Stats", icon: BarChart3 },
];

const TUNE: NavItem[] = [
  { view: "monitor", label: "Monitor", icon: Activity },
  { view: "benchmark", label: "Benchmark", icon: Gauge },
  { view: "optimizer", label: "Optimizer", icon: Zap },
  { view: "settings", label: "Settings", icon: SettingsIcon },
];

function readCollapsed(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) === "1";
  } catch {
    return false;
  }
}

export default function NavRail() {
  const view = useStore((s) => s.view);
  const setView = useStore((s) => s.setView);
  const runningCount = useStore((s) => Object.keys(s.running).length);
  const [collapsed, setCollapsed] = useState(readCollapsed);

  const toggle = () => {
    setCollapsed((current) => {
      const next = !current;
      try {
        localStorage.setItem(STORAGE_KEY, next ? "1" : "0");
      } catch {
        /* a missing localStorage only loses the preference */
      }
      return next;
    });
  };

  const renderItem = ({ view: target, label, icon: Icon }: NavItem) => {
    const active = view === target;
    return (
      <button
        key={target}
        type="button"
        onClick={() => setView(target)}
        aria-label={label}
        title={collapsed ? label : undefined}
        aria-current={active ? "page" : undefined}
        className={`relative flex items-center rounded-[10px] transition ${
          collapsed ? "h-[42px] w-[42px] justify-center" : "h-9 w-full gap-3 px-2.5"
        } ${
          active
            ? "bg-[#ff5d5d]/[0.12] text-[#ff5d5d]"
            : "text-white/40 hover:bg-white/[0.05] hover:text-white"
        }`}
      >
        {active && (
          <span
            className={`absolute rounded-full bg-[#ff5d5d] ${
              collapsed
                ? "-left-[13px] top-3 bottom-3 w-0.5"
                : "-left-3 top-2.5 bottom-2.5 w-0.5"
            }`}
          />
        )}
        <Icon size={18} className="shrink-0" />
        {!collapsed && (
          <span className="min-w-0 flex-1 truncate text-left text-[12.5px] font-medium">
            {label}
          </span>
        )}
        {target === "library" && runningCount > 0 && (
          <span
            className={
              collapsed
                ? "absolute right-1.5 top-1.5 h-1.5 w-1.5 rounded-full bg-signal shadow-[0_0_8px_rgba(92,242,161,0.8)]"
                : "h-1.5 w-1.5 rounded-full bg-signal shadow-[0_0_8px_rgba(92,242,161,0.8)]"
            }
          />
        )}
      </button>
    );
  };

  return (
    <aside
      className={`flex shrink-0 flex-col border-r border-white/[0.06] py-4 transition-[width] duration-200 ease-out ${
        collapsed ? "w-[68px] items-center" : "w-[208px] px-3"
      }`}
    >
      <div
        className={`mb-2 flex h-8 items-center ${
          collapsed ? "justify-center" : "justify-between pl-1"
        }`}
      >
        {!collapsed && <span className="label">Navigation</span>}
        <button
          type="button"
          onClick={toggle}
          aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          title={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          className="flex h-7 w-7 items-center justify-center rounded-md text-white/30 transition hover:bg-white/[0.06] hover:text-white"
        >
          {collapsed ? <ChevronsRight size={15} /> : <ChevronsLeft size={15} />}
        </button>
      </div>

      <nav
        className={`flex flex-col gap-1 ${collapsed ? "items-center" : ""}`}
        aria-label="Main"
      >
        {!collapsed && <div className="label px-2.5 pb-1 pt-2">Play</div>}
        {PLAY.map(renderItem)}
        <div className={`my-2 h-px bg-white/[0.06] ${collapsed ? "w-7" : "mx-1"}`} />
        {!collapsed && <div className="label px-2.5 pb-1">Tune</div>}
        {TUNE.map(renderItem)}
      </nav>

      <div className="mt-auto flex items-center gap-2.5 pt-4">
        <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-gradient-to-br from-[#ff5d5d] to-[#ffb35c] text-[11px] font-extrabold text-[#1a0b0b]">
          R
        </div>
        {!collapsed && (
          <div className="min-w-0">
            <div className="truncate text-[11.5px] font-semibold text-white/80">
              Local profile
            </div>
            <div className="font-mono text-[8px] uppercase tracking-[0.12em] text-dim">
              v0.1.0
            </div>
          </div>
        )}
      </div>
    </aside>
  );
}
