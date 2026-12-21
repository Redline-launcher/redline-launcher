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
      className={`relative h-4 w-[30px] shrink-0 rounded-full border transition-colors duration-150 focus:outline-none focus-visible:ring-1 focus-visible:ring-white/40 disabled:cursor-not-allowed disabled:opacity-40 ${
        checked
          ? "border-[#ff5d5d] bg-[#ff5d5d]"
          : "border-white/[0.16] bg-black/40"
      }`}
    >
      <span
        className={`absolute top-[2px] h-2.5 w-2.5 rounded-full transition-all duration-150 ${
          checked
            ? "left-[16px] bg-[#0a0c12]"
            : "left-[2px] bg-white/30"
        }`}
      />
    </button>
  );
}
