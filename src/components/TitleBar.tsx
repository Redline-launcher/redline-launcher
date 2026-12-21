import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, X } from "lucide-react";

const win = getCurrentWindow();

export default function TitleBar() {
  return (
    <header
      data-tauri-drag-region
      className="flex h-11 shrink-0 select-none items-center justify-between border-b border-white/[0.06] bg-white/[0.02] pl-4"
    >
      <div
        data-tauri-drag-region
        className="flex items-center gap-2.5"
      >
        <span
          data-tauri-drag-region
          className="h-3.5 w-3.5 rounded-full bg-gradient-to-br from-[#7c5cff] to-[#22d3ee] shadow-[0_0_14px_rgba(124,92,255,0.8)]"
        />
        <span
          data-tauri-drag-region
          className="text-sm font-semibold tracking-wide text-white/90"
        >
          Redline
        </span>
      </div>
      <div className="flex h-full items-stretch">
        <button
          type="button"
          aria-label="Minimize"
          onClick={() => void win.minimize()}
          className="flex w-11 items-center justify-center text-white/60 transition hover:bg-white/[0.08] hover:text-white"
        >
          <Minus size={15} />
        </button>
        <button
          type="button"
          aria-label="Toggle maximize"
          onClick={() => void win.toggleMaximize()}
          className="flex w-11 items-center justify-center text-white/60 transition hover:bg-white/[0.08] hover:text-white"
        >
          <Square size={12} />
        </button>
        <button
          type="button"
          aria-label="Close"
          onClick={() => void win.close()}
          className="flex w-11 items-center justify-center text-white/60 transition hover:bg-red-500/80 hover:text-white"
        >
          <X size={16} />
        </button>
      </div>
    </header>
  );
}
