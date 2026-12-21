import type { ReactNode } from "react";

interface StatPillProps {
  label: string;
  value: ReactNode;
  icon?: ReactNode;
}

export default function StatPill({ label, value, icon }: StatPillProps) {
  return (
    <div className="flex items-center gap-2.5 rounded-xl border border-white/[0.07] bg-white/[0.03] px-3 py-2">
      {icon && <span className="shrink-0 text-[#a996ff]">{icon}</span>}
      <div className="min-w-0">
        <div className="text-[10px] font-semibold uppercase tracking-wider text-white/40">
          {label}
        </div>
        <div className="numeric truncate text-sm font-medium text-white/90">
          {value}
        </div>
      </div>
    </div>
  );
}
