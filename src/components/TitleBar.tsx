import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, X } from "lucide-react";
import redlineIcon from "../assets/redline-icon.png";

// Guarded so the UI can also render outside the Tauri shell (browser preview).
const win =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window
    ? getCurrentWindow()
    : null;

export default function TitleBar() {
  return (
    <header
      data-tauri-drag-region
      className="flex h-10 shrink-0 select-none items-center gap-3 border-b border-line bg-[#0c0d10] pl-3.5"
    >
      <div data-tauri-drag-region className="flex items-center gap-2.5">
        <img src={redlineIcon} alt="" className="h-4 w-4 rounded-[3px]" />
        <span
          data-tauri-drag-region
          className="text-[12px] font-bold tracking-[0.18em] text-ink"
        >
          REDLINE
        </span>
        <span className="numeric text-[9px] text-dim">v0.1.0</span>
      </div>
      <div
        data-tauri-drag-region
        className="flex flex-1 justify-center gap-5 font-mono text-[9px] uppercase tracking-[0.14em] text-dim"
      >
        <span>
          MODE <b className="font-medium text-muted">LAUNCHER</b>
        </span>
        <span>
          PROFILE <b className="font-medium text-muted">BOOST</b>
        </span>
      </div>
      <div className="flex h-full items-stretch">
        <button
          type="button"
          aria-label="Minimize"
          onClick={() => void win?.minimize()}
          className="flex w-9 items-center justify-center border-l border-transparent text-muted transition hover:border-line hover:bg-[#1a1c21] hover:text-ink"
        >
          <Minus size={13} />
        </button>
        <button
          type="button"
          aria-label="Toggle maximize"
          onClick={() => void win?.toggleMaximize()}
          className="flex w-9 items-center justify-center border-l border-transparent text-muted transition hover:border-line hover:bg-[#1a1c21] hover:text-ink"
        >
          <Square size={10} />
        </button>
        <button
          type="button"
          aria-label="Close"
          onClick={() => void win?.close()}
          className="flex w-9 items-center justify-center border-l border-transparent text-muted transition hover:border-[#4a1f22] hover:bg-[#2a1113] hover:text-danger"
        >
          <X size={14} />
        </button>
      </div>
    </header>
  );
}
