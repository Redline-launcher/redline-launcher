import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, X } from "lucide-react";
import redlineIcon from "../assets/redline-icon.png";

// Guarded so the UI can also render outside the Tauri shell (browser preview).
const hasTauriWindow =
  typeof window !== "undefined" &&
  Boolean(
    (window as { __TAURI_INTERNALS__?: { metadata?: unknown } })
      .__TAURI_INTERNALS__?.metadata
  );
const win = hasTauriWindow ? getCurrentWindow() : null;

export default function TitleBar() {
  return (
    <header
      data-tauri-drag-region
      className="flex h-[46px] shrink-0 select-none items-center gap-3 border-b border-white/[0.06] pl-4 pr-3"
    >
      <div data-tauri-drag-region className="flex items-center gap-2.5">
        <img src={redlineIcon} alt="" className="h-[17px] w-[17px] rounded" />
        <span
          data-tauri-drag-region
          className="text-[11px] font-extrabold tracking-[0.2em] text-white"
        >
          REDLINE
        </span>
      </div>
      <div className="flex-1" data-tauri-drag-region />
      <div className="flex items-center">
        <button
          type="button"
          aria-label="Minimize"
          onClick={() => void win?.minimize()}
          className="flex h-7 w-9 items-center justify-center rounded-md text-white/50 transition hover:bg-white/[0.07] hover:text-white"
        >
          <Minus size={12} />
        </button>
        <button
          type="button"
          aria-label="Toggle maximize"
          onClick={() => void win?.toggleMaximize()}
          className="flex h-7 w-9 items-center justify-center rounded-md text-white/50 transition hover:bg-white/[0.07] hover:text-white"
        >
          <Square size={10} />
        </button>
        <button
          type="button"
          aria-label="Close"
          onClick={() => void win?.close()}
          className="flex h-7 w-9 items-center justify-center rounded-md text-white/50 transition hover:bg-[#e81123] hover:text-white"
        >
          <X size={13} />
        </button>
      </div>
    </header>
  );
}
