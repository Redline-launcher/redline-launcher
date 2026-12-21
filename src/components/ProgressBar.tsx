interface ProgressBarProps {
  value: number;
  className?: string;
}

/** 0..1 progress with a violet → cyan gradient fill. */
export default function ProgressBar({ value, className = "" }: ProgressBarProps) {
  const clamped = Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0;
  return (
    <div
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(clamped * 100)}
      className={`h-2 w-full overflow-hidden rounded-full bg-white/[0.07] ${className}`}
    >
      <div
        className="h-full rounded-full bg-gradient-to-r from-[#7c5cff] to-[#22d3ee] transition-[width] duration-300 ease-out"
        style={{ width: `${clamped * 100}%` }}
      />
    </div>
  );
}
