import type { ReactNode } from "react";

interface StatPillProps {
  label: string;
  value: ReactNode;
  icon?: ReactNode;
}

export default function StatPill({ label, value, icon }: StatPillProps) {
  return (
    <div className="flex items-center gap-2.5 rounded-[3px] border border-line bg-[#0c0d10] px-3 py-2">
      {icon && <span className="shrink-0 text-amber">{icon}</span>}
      <div className="min-w-0">
        <div className="font-mono text-[8.5px] font-medium uppercase tracking-[0.14em] text-dim">
          {label}
        </div>
        <div className="numeric truncate text-[12px] font-medium text-ink">
          {value}
        </div>
      </div>
    </div>
  );
}
