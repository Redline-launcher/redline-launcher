import { Gauge, Loader2, Play, Trash2, TrendingDown, TrendingUp } from "lucide-react";
import { useEffect, useState } from "react";
import FpsChart from "../components/FpsChart";
import { api } from "../lib/ipc";
import { formatRelative } from "../lib/format";
import { useStore } from "../lib/store";
import type { BenchRecord } from "../lib/types";

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

function mbps(value: number): string {
  return value >= 1000 ? `${(value / 1000).toFixed(1)} GB/s` : `${value} MB/s`;
}

function ops(value: number): string {
  return `${(value / 1_000_000).toFixed(1)}M/s`;
}

function Delta({ current, previous }: { current: number; previous?: number }) {
  if (!previous) {
    return <span className="font-mono text-[9px] text-dim">first run</span>;
  }
  const pct = Math.round(((current - previous) / previous) * 100);
  const up = pct >= 0;
  return (
    <span
      className={`flex items-center gap-1 font-mono text-[9px] ${
        up ? "text-signal" : "text-[#ff8a5c]"
      }`}
    >
      {up ? <TrendingUp size={10} /> : <TrendingDown size={10} />}
      {up ? "+" : ""}
      {pct}%
    </span>
  );
}

function Metric({
  label,
  value,
  hint,
}: {
  label: string;
  value: string;
  hint: string;
}) {
  return (
    <div className="rounded-xl border border-white/[0.07] bg-panel px-4 py-3.5">
      <span className="font-mono text-[8px] uppercase tracking-[0.16em] text-dim">
        {label}
      </span>
      <b className="mt-1.5 block truncate text-[20px] font-extrabold leading-none tracking-[-0.03em]">
        {value}
      </b>
      <small className="mt-1.5 block truncate text-[10px] text-dim">{hint}</small>
    </div>
  );
}

export default function BenchmarkView() {
  const toast = useStore((s) => s.toast);
  const [history, setHistory] = useState<BenchRecord[]>([]);
  const [running, setRunning] = useState(false);
  const [label, setLabel] = useState("");

  useEffect(() => {
    api
      .listBenchmarks()
      .then(setHistory)
      .catch(() => {
        /* list is informational */
      });
  }, []);

  const run = async () => {
    setRunning(true);
    try {
      const record = await api.runBenchmark(
        label.trim() || `Run ${history.length + 1}`
      );
      setHistory((h) => [record, ...h]);
      setLabel("");
      toast("success", `Benchmark finished: score ${record.score}`);
    } catch (err) {
      toast("error", errorMessage(err));
    } finally {
      setRunning(false);
    }
  };

  const remove = async (id: number) => {
    try {
      await api.deleteBenchmark(id);
      setHistory((h) => h.filter((r) => r.id !== id));
    } catch (err) {
      toast("error", errorMessage(err));
    }
  };

  const latest = history[0];
  const previous = history[1];

  return (
    <div className="flex flex-col gap-3.5 pb-6">
      <header className="mb-1 flex flex-wrap items-end gap-3">
        <div>
          <h1 className="text-2xl font-extrabold tracking-[-0.02em] text-ink">
            Benchmark
          </h1>
          <p className="mt-0.5 text-[11.5px] text-white/40">
            Repeatable CPU, memory and disk test - run it before and after a boost
            to compare.
          </p>
        </div>
        <div className="ml-auto flex items-center gap-2.5">
          <input
            value={label}
            onChange={(e) => setLabel(e.target.value)}
            placeholder={`Run ${history.length + 1}`}
            aria-label="Benchmark label"
            className="h-9 w-48 rounded-lg border border-white/[0.1] bg-black/30 px-3 text-[12px] text-ink outline-none placeholder:text-white/25 focus:border-white/[0.28]"
          />
          <button
            type="button"
            className="btn-primary h-9 py-0"
            onClick={() => void run()}
            disabled={running}
          >
            {running ? (
              <Loader2 size={14} className="animate-spin" />
            ) : (
              <Play size={13} />
            )}
            {running ? "Running..." : "Run benchmark"}
          </button>
        </div>
      </header>

      {latest ? (
        <>
          <div className="flex flex-wrap items-center gap-3 rounded-xl border border-white/[0.07] bg-[radial-gradient(90%_130%_at_0%_0%,rgba(255,93,93,0.12),transparent_70%)] bg-panel px-5 py-4">
            <Gauge size={18} className="text-[#ff5d5d]" />
            <div>
              <div className="font-mono text-[8px] uppercase tracking-[0.16em] text-dim">
                Latest score
              </div>
              <div className="flex items-baseline gap-2">
                <b className="text-[28px] font-extrabold leading-none tracking-[-0.04em]">
                  {latest.score}
                </b>
                <Delta current={latest.score} previous={previous?.score} />
              </div>
            </div>
            <span className="ml-auto font-mono text-[9px] uppercase tracking-[0.1em] text-dim">
              {latest.label} · {formatRelative(latest.at)}
            </span>
          </div>

          <div className="grid grid-cols-2 gap-2.5 md:grid-cols-3 xl:grid-cols-5">
            <Metric
              label="CPU single"
              value={ops(latest.cpu_single)}
              hint={`${latest.cpu_single.toLocaleString()} it/s`}
            />
            <Metric
              label="CPU multi"
              value={ops(latest.cpu_multi)}
              hint={`${latest.cpu_multi.toLocaleString()} it/s`}
            />
            <Metric
              label="Memory copy"
              value={mbps(latest.memory_mb_s)}
              hint="read + write"
            />
            <Metric
              label="Disk write"
              value={mbps(latest.disk_write_mb_s)}
              hint="32 MB temp file"
            />
            <Metric
              label="Disk read"
              value={mbps(latest.disk_read_mb_s)}
              hint="32 MB temp file"
            />
          </div>
        </>
      ) : (
        <div className="glass flex flex-col items-center gap-2 px-8 py-12 text-center">
          <Gauge size={26} className="text-white/25" />
          <p className="text-sm text-white/45">
            No benchmarks yet. Run one to get a baseline.
          </p>
        </div>
      )}

      <section className="rounded-[14px] border border-white/[0.07] bg-panel px-5 pb-4 pt-4">
        <div className="mb-2 flex items-baseline gap-2.5">
          <h3 className="text-[13px] font-bold text-ink">History</h3>
          <span className="font-mono text-[8.5px] uppercase tracking-[0.14em] text-dim">
            {history.length} runs
          </span>
        </div>
        {history.length === 0 ? (
          <p className="py-3 text-center text-[11.5px] text-white/30">
            Runs are kept locally so you can compare before and after.
          </p>
        ) : (
          <div className="flex flex-col">
            {history.map((record, i) => (
              <div
                key={record.id}
                className="flex items-center gap-3 border-b border-white/[0.05] py-2 last:border-b-0"
              >
                <span className="w-10 shrink-0 font-mono text-[8.5px] text-dim">
                  #{history.length - i}
                </span>
                <span className="min-w-0 flex-1 truncate text-[11.5px] text-white/65">
                  {record.label}
                </span>
                <span className="shrink-0 font-mono text-[8.5px] text-dim">
                  {formatRelative(record.at)}
                </span>
                <span className="numeric w-14 shrink-0 text-right font-mono text-[10px] text-white/60">
                  {record.score}
                </span>
                <Delta current={record.score} previous={history[i + 1]?.score} />
                <button
                  type="button"
                  aria-label={`Delete ${record.label}`}
                  onClick={() => void remove(record.id)}
                  className="shrink-0 rounded-md p-1 text-white/30 transition hover:bg-white/[0.06] hover:text-[#ff9b9b]"
                >
                  <Trash2 size={12} />
                </button>
              </div>
            ))}
          </div>
        )}
      </section>

      <FpsChart />

      <p className="px-1 text-[10px] leading-relaxed text-white/25">
        The benchmark measures CPU throughput, memory copy speed and disk
        throughput. The FPS chart is a logbook: enter the lowest, average and
        highest FPS after a session. Automatic frame capture needs a separate
        capture driver (for example PresentMon), which Redline does not ship.
      </p>
    </div>
  );
}
