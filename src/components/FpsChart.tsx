import { Loader2, Plus, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api } from "../lib/ipc";
import { formatRelative } from "../lib/format";
import { useStore } from "../lib/store";
import type { FpsRecord } from "../lib/types";

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

const inputClass =
  "h-8 rounded-md border border-white/[0.1] bg-black/30 px-2 text-[11px] text-ink outline-none placeholder:text-white/25 focus:border-white/[0.28]";

/** FPS logbook: lowest / average / highest per record, per game and overall. */
export default function FpsChart() {
  const games = useStore((s) => s.games);
  const toast = useStore((s) => s.toast);
  const [records, setRecords] = useState<FpsRecord[]>([]);
  const [filter, setFilter] = useState<"all" | number>("all");
  const [gameId, setGameId] = useState<number | "">("");
  const [min, setMin] = useState("");
  const [avg, setAvg] = useState("");
  const [max, setMax] = useState("");
  const [note, setNote] = useState("");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    api
      .listFpsRecords(null)
      .then(setRecords)
      .catch(() => {
        /* list is informational */
      });
  }, []);

  const visible = useMemo(
    () => (filter === "all" ? records : records.filter((r) => r.game_id === filter)),
    [records, filter]
  );

  const summary = useMemo(() => {
    if (visible.length === 0) return null;
    return {
      low: Math.min(...visible.map((r) => r.min_fps)),
      avg: visible.reduce((sum, r) => sum + r.avg_fps, 0) / visible.length,
      high: Math.max(...visible.map((r) => r.max_fps)),
    };
  }, [visible]);

  const peak = Math.max(...visible.map((r) => r.max_fps), 1);
  const target =
    filter === "all"
      ? "Overall"
      : records.find((r) => r.game_id === filter)?.game_name ??
        games.find((g) => g.id === filter)?.name ??
        "Game";

  const add = async () => {
    const id = gameId === "" ? games[0]?.id : gameId;
    const minV = Number(min);
    const avgV = Number(avg);
    const maxV = Number(max);
    if (!id) {
      toast("info", "Add a game first");
      return;
    }
    if (
      [minV, avgV, maxV].some((v) => !Number.isFinite(v) || v < 0) ||
      !(minV <= avgV && avgV <= maxV)
    ) {
      toast("error", "Use 0 <= lowest <= average <= highest");
      return;
    }
    setSaving(true);
    try {
      const record = await api.addFpsRecord(id, minV, maxV, avgV, note.trim());
      setRecords((r) => [record, ...r]);
      setMin("");
      setAvg("");
      setMax("");
      setNote("");
      toast("success", `FPS recorded for ${record.game_name}`);
    } catch (err) {
      toast("error", errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const remove = async (id: number) => {
    try {
      await api.deleteFpsRecord(id);
      setRecords((r) => r.filter((x) => x.id !== id));
    } catch (err) {
      toast("error", errorMessage(err));
    }
  };

  return (
    <section className="rounded-[14px] border border-white/[0.07] bg-panel px-5 pb-5 pt-4">
      <div className="mb-3 flex flex-wrap items-center gap-2.5">
        <h3 className="text-[13px] font-bold text-ink">FPS chart</h3>
        <span className="font-mono text-[8.5px] uppercase tracking-[0.14em] text-dim">
          Lowest · Average · Highest
        </span>
        <select
          value={String(filter)}
          onChange={(e) =>
            setFilter(e.target.value === "all" ? "all" : Number(e.target.value))
          }
          aria-label="FPS chart filter"
          className="ml-auto h-7 cursor-pointer rounded-md border border-white/[0.1] bg-black/30 px-2 font-mono text-[9px] uppercase tracking-[0.08em] text-muted outline-none hover:text-ink"
        >
          <option value="all" className="bg-panel">Overall</option>
          {games.map((g) => (
            <option key={g.id} value={g.id} className="bg-panel">
              {g.name}
            </option>
          ))}
        </select>
      </div>

      {summary ? (
        <>
          <div className="mb-4 grid grid-cols-3 gap-2.5">
            {[
              ["Lowest", summary.low, "min"],
              ["Average", summary.avg, "avg"],
              ["Highest", summary.high, "max"],
            ].map(([label, value, kind]) => (
              <div
                key={label as string}
                className="rounded-lg border border-white/[0.07] bg-white/[0.02] px-3 py-2.5"
              >
                <div className="font-mono text-[8px] uppercase tracking-[0.16em] text-dim">
                  {target} · {label}
                </div>
                <div
                  className={`numeric mt-1 text-[22px] font-extrabold leading-none tracking-[-0.03em] ${
                    kind === "avg"
                      ? "text-[#ff5d5d]"
                      : kind === "max"
                        ? "text-ink"
                        : "text-white/45"
                  }`}
                >
                  {Math.round(value as number)}
                  <span className="ml-1 text-[10px] font-medium text-dim">fps</span>
                </div>
              </div>
            ))}
          </div>

          <div className="flex h-[164px] items-end gap-2.5 overflow-x-auto border-b border-white/[0.06] pb-2">
            {[...visible].reverse().map((r) => (
              <div
                key={r.id}
                className="group flex min-w-[44px] flex-1 flex-col items-center gap-1.5"
              >
                <div className="flex h-[128px] items-end gap-[3px]">
                  <span
                    title={`lowest ${r.min_fps.toFixed(1)}`}
                    className="w-1.5 rounded-t-sm bg-white/20"
                    style={{ height: `${(r.min_fps / peak) * 100}%` }}
                  />
                  <span
                    title={`average ${r.avg_fps.toFixed(1)}`}
                    className="w-1.5 rounded-t-sm bg-[#ff5d5d]"
                    style={{ height: `${(r.avg_fps / peak) * 100}%` }}
                  />
                  <span
                    title={`highest ${r.max_fps.toFixed(1)}`}
                    className="w-1.5 rounded-t-sm bg-white/80"
                    style={{ height: `${(r.max_fps / peak) * 100}%` }}
                  />
                </div>
                <span
                  className="w-14 truncate text-center font-mono text-[7.5px] uppercase tracking-[0.06em] text-white/25"
                  title={r.game_name}
                >
                  {r.game_name}
                </span>
              </div>
            ))}
          </div>
          <div className="mt-2 flex items-center gap-4 font-mono text-[8px] uppercase tracking-[0.1em] text-dim">
            <span className="flex items-center gap-1.5"><i className="h-2 w-1.5 rounded-sm bg-white/20" /> Lowest</span>
            <span className="flex items-center gap-1.5"><i className="h-2 w-1.5 rounded-sm bg-[#ff5d5d]" /> Average</span>
            <span className="flex items-center gap-1.5"><i className="h-2 w-1.5 rounded-sm bg-white/80" /> Highest</span>
            <span className="ml-auto">{visible.length} records</span>
          </div>
        </>
      ) : (
        <p className="py-6 text-center text-[11.5px] text-white/30">
          No FPS records yet. Add one below after playing.
        </p>
      )}

      {/* Record form */}
      <div className="mt-4 flex flex-wrap items-center gap-2 border-t border-white/[0.06] pt-3.5">
        <select
          value={gameId === "" ? String(games[0]?.id ?? "") : String(gameId)}
          onChange={(e) => setGameId(Number(e.target.value))}
          aria-label="Game"
          disabled={games.length === 0}
          className={`${inputClass} max-w-[170px] cursor-pointer`}
        >
          {games.map((g) => (
            <option key={g.id} value={g.id} className="bg-panel">
              {g.name}
            </option>
          ))}
        </select>
        <input value={min} onChange={(e) => setMin(e.target.value)} inputMode="decimal" placeholder="Lowest" aria-label="Lowest FPS" className={`${inputClass} w-20`} />
        <input value={avg} onChange={(e) => setAvg(e.target.value)} inputMode="decimal" placeholder="Average" aria-label="Average FPS" className={`${inputClass} w-20`} />
        <input value={max} onChange={(e) => setMax(e.target.value)} inputMode="decimal" placeholder="Highest" aria-label="Highest FPS" className={`${inputClass} w-20`} />
        <input value={note} onChange={(e) => setNote(e.target.value)} placeholder="Note (map, settings...)" aria-label="Note" className={`${inputClass} min-w-[140px] flex-1`} />
        <button
          type="button"
          onClick={() => void add()}
          disabled={saving || games.length === 0}
          className="btn-primary h-8 py-0 text-[11px]"
        >
          {saving ? <Loader2 size={12} className="animate-spin" /> : <Plus size={12} />}
          Record
        </button>
      </div>

      {visible.length > 0 && (
        <div className="mt-3 max-h-40 overflow-y-auto pr-1">
          {visible.map((r) => (
            <div
              key={r.id}
              className="flex items-center gap-3 border-b border-white/[0.05] py-1.5 last:border-b-0"
            >
              <span className="w-32 shrink-0 truncate text-[11px] font-semibold text-white/65">{r.game_name}</span>
              <span className="numeric font-mono text-[9px] text-white/35">
                {r.min_fps.toFixed(0)} / {r.avg_fps.toFixed(0)} / {r.max_fps.toFixed(0)} fps
              </span>
              {r.note && <span className="min-w-0 flex-1 truncate text-[10px] text-white/25">{r.note}</span>}
              <span className="ml-auto shrink-0 font-mono text-[8.5px] text-dim">{formatRelative(r.at)}</span>
              <button
                type="button"
                aria-label="Delete FPS record"
                onClick={() => void remove(r.id)}
                className="shrink-0 rounded-md p-1 text-white/25 transition hover:bg-white/[0.06] hover:text-[#ff9b9b]"
              >
                <Trash2 size={11} />
              </button>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
