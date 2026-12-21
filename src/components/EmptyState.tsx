import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

interface EmptyStateProps {
  icon: LucideIcon;
  title: string;
  message: string;
  children?: ReactNode;
  compact?: boolean;
}

export default function EmptyState({
  icon: Icon,
  title,
  message,
  children,
  compact = false,
}: EmptyStateProps) {
  return (
    <div
      className={`glass flex flex-col items-center justify-center text-center ${
        compact ? "px-6 py-10" : "px-8 py-16"
      }`}
    >
      <div
        className={`mb-4 flex items-center justify-center rounded-2xl border border-white/10 bg-gradient-to-br from-[#7c5cff]/25 to-[#22d3ee]/10 text-[#a996ff] ${
          compact ? "h-12 w-12" : "h-16 w-16"
        }`}
      >
        <Icon size={compact ? 22 : 28} />
      </div>
      <h2 className="text-lg font-semibold text-white">{title}</h2>
      <p className="mt-1.5 max-w-md text-sm leading-relaxed text-white/50">
        {message}
      </p>
      {children && (
        <div className="mt-6 flex flex-wrap items-center justify-center gap-3">
          {children}
        </div>
      )}
    </div>
  );
}
