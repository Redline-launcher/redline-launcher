interface ProgressBarProps {
  value: number;
  className?: string;
}

/** 0..1 progress as a flat hardware meter. */
export default function ProgressBar({ value, className = "" }: ProgressBarProps) {
  const clamped = Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0;
  return (
    <div
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(clamped * 100)}
      className={`h-1.5 w-full overflow-hidden bg-line ${className}`}
    >
      <div
        className="h-full bg-[#ff5d5d] transition-[width] duration-300 ease-out"
        style={{ width: `${clamped * 100}%` }}
      />
    </div>
  );
}
