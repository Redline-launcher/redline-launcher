import { Library, Settings as SettingsIcon, Star, Zap } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useStore } from "../lib/store";
import type { View } from "../lib/types";

interface NavItem {
  view: View;
  label: string;
  index: string;
  icon: LucideIcon;
}

const NAV_ITEMS: NavItem[] = [
  { view: "library", label: "Library", index: "L", icon: Library },
  { view: "favorites", label: "Favorites", index: "F", icon: Star },
  { view: "optimizer", label: "Optimizer", index: "O", icon: Zap },
  { view: "settings", label: "Settings", index: "S", icon: SettingsIcon },
];

function StatusRow({
  label,
  value,
  tone = "muted",
}: {
  label: string;
  value: string;
  tone?: "muted" | "ok" | "warn";
}) {
  const toneClass =
    tone === "ok" ? "text-signal" : tone === "warn" ? "text-amber" : "text-muted";
  return (
    <div className="flex items-center justify-between border-b border-line px-2.5 py-2 font-mono text-[9.5px] uppercase tracking-[0.1em] text-dim last:border-b-0">
      <span>{label}</span>
      <b className={`flex items-center gap-1.5 font-medium ${toneClass}`}>
        <span
          className={`h-1 w-1 rounded-full ${
            tone === "ok"
              ? "bg-signal shadow-[0_0_6px_rgba(142,240,166,0.7)]"
              : tone === "warn"
                ? "bg-amber shadow-[0_0_6px_rgba(242,181,68,0.7)]"
                : "bg-line-2"
          }`}
        />
        {value}
      </b>
    </div>
  );
}

export default function Sidebar() {
  const view = useStore((s) => s.view);
  const setView = useStore((s) => s.setView);
  const games = useStore((s) => s.games);
  const runningCount = useStore((s) => Object.keys(s.running).length);
  const report = useStore((s) => s.report);

  const counts: Partial<Record<View, number>> = {
    library: games.length,
    favorites: games.filter((g) => g.favorite).length,
  };

  return (
    <aside className="flex w-52 shrink-0 flex-col border-r border-line bg-panel px-3 pb-3 pt-4">
      <div className="label px-2">01 / Play</div>
      <nav className="mt-1.5 flex flex-col" aria-label="Main">
        {NAV_ITEMS.slice(0, 2).map(({ view: target, label, index, icon: Icon }) => {
          const active = view === target;
          return (
            <button
              key={target}
              type="button"
              onClick={() => setView(target)}
              aria-current={active ? "page" : undefined}
              className={`mb-0.5 flex items-center gap-2.5 rounded-[3px] border px-2 py-2 text-left text-[12.5px] font-medium transition-colors ${
                active
                  ? "border-line-2 bg-panel-2 text-ink"
                  : "border-transparent text-muted hover:bg-[#16181c] hover:text-ink"
              }`}
            >
              <span
                className={`w-3 shrink-0 font-mono text-[9px] ${
                  active ? "text-amber" : "text-dim"
                }`}
              >
                {index}
              </span>
              <Icon size={14} className="shrink-0 opacity-75" />
              <span className="flex-1">{label}</span>
              {target === "library" && runningCount > 0 ? (
                <span className="numeric flex h-4 min-w-4 items-center justify-center rounded-[2px] border border-signal/30 bg-signal/10 px-1 text-[9px] font-semibold text-signal">
                  {runningCount}
                </span>
              ) : counts[target] !== undefined ? (
                <span className="numeric rounded-[2px] border border-line px-1.5 py-0.5 text-[9px] text-dim">
                  {counts[target]}
                </span>
              ) : null}
            </button>
          );
        })}

        <div className="label mt-4 px-2">02 / Tune</div>
        {NAV_ITEMS.slice(2).map(({ view: target, label, index, icon: Icon }) => {
          const active = view === target;
          return (
            <button
              key={target}
              type="button"
              onClick={() => setView(target)}
              aria-current={active ? "page" : undefined}
              className={`mb-0.5 flex items-center gap-2.5 rounded-[3px] border px-2 py-2 text-left text-[12.5px] font-medium transition-colors ${
                active
                  ? "border-line-2 bg-panel-2 text-ink"
                  : "border-transparent text-muted hover:bg-[#16181c] hover:text-ink"
              }`}
            >
              <span
                className={`w-3 shrink-0 font-mono text-[9px] ${
                  active ? "text-amber" : "text-dim"
                }`}
              >
                {index}
              </span>
              <Icon size={14} className="shrink-0 opacity-75" />
              <span className="flex-1">{label}</span>
              <span
                className={`h-1 w-1 rounded-full ${
                  active ? "bg-amber shadow-[0_0_6px_rgba(242,181,68,0.8)]" : "bg-line-2"
                }`}
              />
            </button>
          );
        })}
      </nav>

      <div className="mt-auto border border-line bg-[#0c0d10]">
        <StatusRow
          label="Running"
          value={String(runningCount)}
          tone={runningCount > 0 ? "ok" : "muted"}
        />
        <StatusRow
          label="Helper"
          value={report?.helper_connected ? "Online" : "Offline"}
          tone={report?.helper_connected ? "ok" : "warn"}
        />
        <StatusRow
          label="Plan"
          value={report?.active_power_plan ?? "Unknown"}
          tone="muted"
        />
        <StatusRow label="Build" value="v0.1.0" tone="muted" />
      </div>
    </aside>
  );
}
