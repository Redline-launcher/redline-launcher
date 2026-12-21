interface ToggleProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  label?: string;
}

export default function Toggle({
  checked,
  onChange,
  disabled = false,
  label,
}: ToggleProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={`relative h-5 w-9 shrink-0 rounded-[2px] border transition-colors duration-150 focus:outline-none focus-visible:ring-1 focus-visible:ring-amber/60 disabled:cursor-not-allowed disabled:opacity-40 ${
        checked
          ? "border-amber/70 bg-amber/20"
          : "border-line bg-black/40"
      }`}
    >
      <span
        className={`absolute top-[3px] h-3 w-3 rounded-[1px] transition-all duration-150 ${
          checked
            ? "left-[19px] bg-amber shadow-[0_0_8px_rgba(242,181,68,0.8)]"
            : "left-[3px] bg-line-2"
        }`}
      />
    </button>
  );
}
