import { Info, Plus, X } from "lucide-react";
import { useState } from "react";
import type { ReactNode } from "react";
import { useStore } from "../../lib/store";
import type { BoostSettings, PowerTarget, Settings } from "../../lib/types";
import Toggle from "../Toggle";

interface BoostTogglesProps {
  settings: Settings;
  onSave: (next: Settings) => void;
}

function Row({
  title,
  description,
  checked,
  onChange,
  disabled,
  children,
}: {
  title: string;
  description?: string;
  checked?: boolean;
  onChange?: (value: boolean) => void;
  disabled?: boolean;
  children?: ReactNode;
}) {
  return (
    <div className="glass px-4 py-3.5">
      <div className="flex items-start gap-4">
        <div className="min-w-0 flex-1">
          <div className="text-sm font-medium text-white">{title}</div>
          {description && (
            <p className="mt-0.5 text-xs leading-relaxed text-white/45">
              {description}
            </p>
          )}
        </div>
        {onChange && (
          <Toggle
            checked={Boolean(checked)}
            onChange={onChange}
            disabled={disabled}
            label={title}
          />
        )}
      </div>
      {children}
    </div>
  );
}

function SubToggle({
  label,
  checked,
  onChange,
  disabled,
}: {
  label: string;
  checked: boolean;
  onChange: (value: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <div className="flex items-center justify-between gap-3 py-1.5">
      <span className="text-xs text-white/65">{label}</span>
      <Toggle checked={checked} onChange={onChange} disabled={disabled} label={label} />
    </div>
  );
}

const POWER_TARGETS: Array<{ value: PowerTarget; label: string }> = [
  { value: "ultimate", label: "Ultimate (fallback High)" },
  { value: "high", label: "High" },
];

/** The Boost profile editor: one toggle per pipeline step. */
export default function BoostToggles({ settings, onSave }: BoostTogglesProps) {
  const toast = useStore((s) => s.toast);
  const [extraInput, setExtraInput] = useState("");
  const boost = settings.boost;

  function setBoost<K extends keyof BoostSettings>(key: K, value: BoostSettings[K]) {
    onSave({ ...settings, boost: { ...boost, [key]: value } });
  }

  const addExtraProcess = () => {
    const name = extraInput.trim().toLowerCase();
    setExtraInput("");
    if (!name) return;
    if (!name.endsWith(".exe")) {
      toast("info", "Enter a process name ending in .exe, e.g. obs64.exe");
      return;
    }
    if (boost.throttle_extra.some((p) => p.toLowerCase() === name)) return;
    setBoost("throttle_extra", [...boost.throttle_extra, name]);
  };

  const removeExtraProcess = (name: string) => {
    setBoost(
      "throttle_extra",
      boost.throttle_extra.filter((p) => p !== name)
    );
  };

  return (
    <section aria-label="Boost steps">
      <div className="mb-3">
        <h2 className="text-lg font-semibold tracking-tight text-white">
          Boost steps
        </h2>
        <p className="mt-0.5 text-xs text-white/45">
          Choose what Boost &amp; Launch applies. Changes save automatically.
        </p>
      </div>

      <div className="space-y-2.5">
        {/* Power plan */}
        <Row
          title="Power plan"
          description="Switch Windows to a high-performance power plan while gaming and restore the previous plan when the game exits."
          checked={boost.power_plan}
          onChange={(v) => setBoost("power_plan", v)}
        >
          <div
            className={`mt-3 inline-flex flex-wrap rounded-xl border border-white/10 bg-black/30 p-1 transition-opacity ${
              boost.power_plan ? "" : "pointer-events-none opacity-40"
            }`}
            role="group"
            aria-label="Power plan target"
          >
            {POWER_TARGETS.map((target) => {
              const active = boost.power_target === target.value;
              return (
                <button
                  key={target.value}
                  type="button"
                  aria-pressed={active}
                  disabled={!boost.power_plan}
                  onClick={() => setBoost("power_target", target.value)}
                  className={`rounded-lg px-3 py-1 text-xs font-medium transition ${
                    active
                      ? "bg-gradient-to-r from-[#7c5cff] to-[#22d3ee] text-white shadow"
                      : "text-white/55 hover:text-white"
                  }`}
                >
                  {target.label}
                </button>
              );
            })}
          </div>
        </Row>

        {/* Process priority */}
        <Row
          title="Process priority"
          description="High priority — raises the game's CPU scheduling priority while it runs."
          checked={boost.process_priority}
          onChange={(v) => setBoost("process_priority", v)}
        />

        {/* P-core affinity */}
        <Row
          title="P-core affinity"
          description="P-cores only — skipped on non-hybrid CPUs."
          checked={boost.pcore_affinity}
          onChange={(v) => setBoost("pcore_affinity", v)}
        />

        {/* Background throttle */}
        <Row
          title="Background throttle"
          description="Temporarily lower the priority of browsers, launchers, and other background apps while gaming."
          checked={boost.background_throttle}
          onChange={(v) => setBoost("background_throttle", v)}
        >
          <div
            className={`mt-3 space-y-0.5 border-l-2 border-white/[0.07] pl-3.5 ${
              boost.background_throttle ? "" : "opacity-40"
            }`}
          >
            <SubToggle
              label="Browsers (Chrome, Edge, Firefox, Brave)"
              checked={boost.throttle_browsers}
              onChange={(v) => setBoost("throttle_browsers", v)}
              disabled={!boost.background_throttle}
            />
            <SubToggle
              label="Spotify"
              checked={boost.throttle_spotify}
              onChange={(v) => setBoost("throttle_spotify", v)}
              disabled={!boost.background_throttle}
            />
            <SubToggle
              label="OneDrive"
              checked={boost.throttle_onedrive}
              onChange={(v) => setBoost("throttle_onedrive", v)}
              disabled={!boost.background_throttle}
            />
            <SubToggle
              label="RGB software"
              checked={boost.throttle_rgb}
              onChange={(v) => setBoost("throttle_rgb", v)}
              disabled={!boost.background_throttle}
            />
            <SubToggle
              label="Game launchers (Steam, Epic, GOG...)"
              checked={boost.throttle_launchers}
              onChange={(v) => setBoost("throttle_launchers", v)}
              disabled={!boost.background_throttle}
            />

            <div className="pt-2">
              <div className="mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-white/40">
                Extra processes
              </div>
              {boost.throttle_extra.length > 0 && (
                <div className="mb-2 flex flex-wrap gap-1.5">
                  {boost.throttle_extra.map((proc) => (
                    <span
                      key={proc}
                      className="numeric inline-flex items-center gap-1 rounded-full border border-white/10 bg-white/[0.06] px-2 py-0.5 text-[11px] text-white/75"
                    >
                      {proc}
                      <button
                        type="button"
                        aria-label={`Remove ${proc}`}
                        disabled={!boost.background_throttle}
                        onClick={() => removeExtraProcess(proc)}
                        className="rounded-full p-0.5 text-white/45 transition hover:bg-white/10 hover:text-red-300"
                      >
                        <X size={11} />
                      </button>
                    </span>
                  ))}
                </div>
              )}
              <div className="flex gap-2">
                <input
                  value={extraInput}
                  onChange={(e) => setExtraInput(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      addExtraProcess();
                    }
                  }}
                  disabled={!boost.background_throttle}
                  placeholder="obs64.exe"
                  aria-label="Add extra process to throttle"
                  spellCheck={false}
                  className="field numeric min-w-0 flex-1 py-1.5 text-xs placeholder-white/25"
                />
                <button
                  type="button"
                  className="btn-secondary px-3 py-1.5 text-xs"
                  onClick={addExtraProcess}
                  disabled={!boost.background_throttle || extraInput.trim() === ""}
                >
                  <Plus size={13} />
                  Add
                </button>
              </div>
            </div>
          </div>
        </Row>

        {/* RAM trim */}
        <Row
          title="RAM trim"
          description="Purge standby memory list before launch (uses the admin helper)."
          checked={boost.ram_trim}
          onChange={(v) => setBoost("ram_trim", v)}
        />

        {/* Game Mode */}
        <Row
          title="Game Mode"
          description="Ensure Game Mode is on."
          checked={boost.game_mode}
          onChange={(v) => setBoost("game_mode", v)}
        />

        {/* HAGS (info only) */}
        <div className="glass px-4 py-3.5">
          <div className="flex items-start gap-4">
            <div className="min-w-0 flex-1">
              <div className="text-sm font-medium text-white">
                Hardware-Accelerated GPU Scheduling (HAGS)
              </div>
              <p className="mt-0.5 text-xs leading-relaxed text-white/45">
                Checked before launch, never changed.
              </p>
            </div>
            <span className="inline-flex shrink-0 items-center gap-1 rounded-full border border-white/10 bg-white/[0.05] px-2.5 py-1 text-[11px] font-medium text-white/55">
              <Info size={12} />
              Check only
            </span>
          </div>
        </div>

        {/* GPU binding */}
        <Row
          title="GPU binding"
          description="Bind discrete GPU via UserGpuPreferences (applies to the next launch too)."
          checked={boost.gpu_binding}
          onChange={(v) => setBoost("gpu_binding", v)}
        />

        {/* Cache before launch */}
        <Row
          title="Cache clean before launch"
          description="Clean caches before launch — runs the cleaner synchronously with a Cancel launch option."
          checked={boost.cache_before_launch}
          onChange={(v) => setBoost("cache_before_launch", v)}
        />
      </div>
    </section>
  );
}
