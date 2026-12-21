import { useEffect } from "react";
import BoostToggles from "../components/optimizer/BoostToggles";
import CacheCleaner from "../components/optimizer/CacheCleaner";
import PerformanceCenter from "../components/PerformanceCenter";
import SystemReportStrip from "../components/optimizer/SystemReportStrip";
import { useStore } from "../lib/store";

export default function OptimizerView() {
  const settings = useStore((s) => s.settings);
  const report = useStore((s) => s.report);
  const refreshSettings = useStore((s) => s.refreshSettings);
  const refreshReport = useStore((s) => s.refreshReport);
  const saveSettings = useStore((s) => s.saveSettings);

  useEffect(() => {
    if (!settings) void refreshSettings();
    if (!report) void refreshReport();
    // Only on mount: data is refreshed elsewhere when it changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className="flex flex-col gap-6 pb-6">
      <header>
        <div className="label">Module 02 / Tuning</div>
        <h1 className="mt-1 text-[30px] font-bold uppercase leading-none tracking-[0.06em] text-ink">
          Optimizer
        </h1>
        <p className="mt-2 text-[12.5px] text-muted">
          Pick the steps Boost &amp; Launch applies, and clean caches on your
          terms.
        </p>
      </header>

      <PerformanceCenter />

      <SystemReportStrip report={report} />

      <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
        <div className="min-w-0">
          {settings ? (
            <BoostToggles settings={settings} onSave={(next) => void saveSettings(next)} />
          ) : (
            <div className="glass p-6 text-sm text-dim">
              Loading boost settings...
            </div>
          )}
        </div>
        <div className="min-w-0">
          <CacheCleaner />
        </div>
      </div>
    </div>
  );
}
