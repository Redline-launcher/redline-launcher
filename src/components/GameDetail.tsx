import { AnimatePresence, motion } from "framer-motion";
import {
  Calendar,
  Clock,
  Copy,
  HardDrive,
  Loader2,
  Play,
  Square,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api, errorMessage } from "../lib/ipc";
import { formatBytes, formatDuration, formatRelative } from "../lib/format";
import { useStore } from "../lib/store";
import type { Game, GamePatch } from "../lib/types";
import CoverArt from "./CoverArt";
import Modal from "./Modal";
import StatPill from "./StatPill";

/** Right-hand slide-over for the selected game. */
export default function GameDetail() {
  const selectedGameId = useStore((s) => s.selectedGameId);
  const games = useStore((s) => s.games);
  const selectGame = useStore((s) => s.selectGame);
  const game =
    selectedGameId == null
      ? null
      : games.find((g) => g.id === selectedGameId) ?? null;

  return (
    <AnimatePresence>
      {game && [
        <motion.div
          key="detail-backdrop"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.18 }}
          onClick={() => selectGame(null)}
          className="fixed inset-0 z-40 bg-black/55"
          aria-hidden="true"
        />,
        <DetailPanel
          key="detail-panel"
          game={game}
          onClose={() => selectGame(null)}
        />,
      ]}
    </AnimatePresence>
  );
}

function DetailPanel({ game, onClose }: { game: Game; onClose: () => void }) {
  const running = useStore((s) => s.running[game.id]);
  const refreshGames = useStore((s) => s.refreshGames);
  const selectGame = useStore((s) => s.selectGame);
  const toast = useStore((s) => s.toast);

  const [name, setName] = useState(game.name);
  const [description, setDescription] = useState(game.description);
  const [args, setArgs] = useState(game.args);
  const [confirmRemove, setConfirmRemove] = useState(false);
  const [deleteCover, setDeleteCover] = useState(false);
  const [removing, setRemoving] = useState(false);
  const nameCancelled = useRef(false);

  useEffect(() => setName(game.name), [game.name]);
  useEffect(() => setDescription(game.description), [game.description]);
  useEffect(() => setArgs(game.args), [game.args]);

  const savePatch = async (patch: GamePatch) => {
    try {
      await api.updateGame(game.id, patch);
      await refreshGames();
    } catch (err) {
      toast("error", errorMessage(err));
      await refreshGames();
    }
  };

  const commitName = () => {
    if (nameCancelled.current) {
      nameCancelled.current = false;
      setName(game.name);
      return;
    }
    const trimmed = name.trim();
    if (!trimmed || trimmed === game.name) {
      setName(game.name);
      return;
    }
    void savePatch({ name: trimmed });
  };

  const commitDescription = () => {
    if (description !== game.description) void savePatch({ description });
  };

  const commitArgs = () => {
    if (args !== game.args) void savePatch({ args });
  };

  const copyInstallDir = async () => {
    try {
      await navigator.clipboard.writeText(game.install_dir || game.exe_path);
      toast("success", "Path copied to clipboard");
    } catch {
      toast("error", "Could not copy the path to the clipboard");
    }
  };

  const handlePlay = async () => {
    try {
      await api.launchGame(game.id);
    } catch (err) {
      toast("error", errorMessage(err));
    }
  };

  const handleStop = async () => {
    try {
      await api.stopGame(game.id);
    } catch (err) {
      toast("error", errorMessage(err));
    }
  };

  const handleRemove = async () => {
    setRemoving(true);
    try {
      await api.removeGame(game.id, deleteCover);
      await refreshGames();
      selectGame(null);
      setConfirmRemove(false);
      toast("info", `Removed ${game.name}`);
    } catch (err) {
      toast("error", errorMessage(err));
    } finally {
      setRemoving(false);
    }
  };

  const isRunning = Boolean(running);
  const installDir = game.install_dir || game.exe_path;

  return (
    <motion.aside
      initial={{ x: "100%" }}
      animate={{ x: 0 }}
      exit={{ x: "100%" }}
      transition={{ type: "spring", stiffness: 320, damping: 34 }}
      className="fixed inset-y-0 right-0 z-50 flex w-[460px] max-w-full flex-col border-l border-line-2 bg-panel shadow-2xl shadow-black/70"
      aria-label={`${game.name} details`}
    >
      <div className="relative h-52 shrink-0 overflow-hidden border-b border-line">
        <div className="absolute inset-0 scale-125 opacity-50 blur-2xl">
          <CoverArt game={game} />
        </div>
        <div className="absolute inset-0 bg-[radial-gradient(90%_80%_at_50%_0%,rgba(255,93,93,0.18),transparent_65%)]" />
        <div className="relative flex h-full items-center justify-center">
          <div className="h-28 w-28 overflow-hidden rounded-[22px] border border-white/[0.18] shadow-[0_30px_60px_-20px_rgba(0,0,0,0.9),0_0_60px_-18px_rgba(255,93,93,0.55)]">
            <CoverArt game={game} />
          </div>
        </div>
        <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-panel via-transparent to-transparent" />
        <div className="absolute left-4 top-3">
          <span className="font-mono text-[9px] uppercase tracking-[0.16em] text-white/45">
            G-{String(game.id).padStart(3, "0")} / DETAIL
          </span>
        </div>
        <button
          type="button"
          aria-label="Close details"
          onClick={onClose}
          className="absolute right-3 top-3 rounded-md border border-line bg-[#0c0d10]/80 p-1.5 text-muted transition hover:border-line-2 hover:text-ink"
        >
          <X size={14} />
        </button>
      </div>

      <div className="min-h-0 flex-1 space-y-4 overflow-y-auto px-5 py-4">
        <div>
          <label htmlFor="detail-name" className="sr-only">
            Game name
          </label>
          <input
            id="detail-name"
            value={name}
            onChange={(e) => setName(e.target.value)}
            onBlur={commitName}
            onKeyDown={(e) => {
              if (e.key === "Enter") e.currentTarget.blur();
              if (e.key === "Escape") {
                nameCancelled.current = true;
                setName(game.name);
                e.currentTarget.blur();
              }
            }}
            className="-mx-1.5 w-[calc(100%+0.75rem)] rounded-lg border border-transparent bg-transparent px-1.5 py-0.5 text-xl font-semibold text-white outline-none transition hover:border-white/10 focus:border-white/30 focus:bg-white/[0.04]"
          />
        </div>

        <div className="flex items-center gap-2">
          <span className="chip shrink-0">
            {game.source === "steam" ? "Steam" : "Manual"}
          </span>
          <span
            className="numeric min-w-0 flex-1 truncate text-xs text-dim"
            title={installDir}
          >
            {installDir}
          </span>
          <button
            type="button"
            aria-label="Copy install path"
            title="Copy install path"
            onClick={() => void copyInstallDir()}
            className="shrink-0 rounded-lg p-1.5 text-dim transition hover:bg-white/10 hover:text-ink"
          >
            <Copy size={14} />
          </button>
        </div>

        <textarea
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          onBlur={commitDescription}
          rows={3}
          placeholder="Add a description..."
          aria-label="Description"
          className="field resize-none leading-relaxed"
        />

        <div className="grid grid-cols-3 gap-2">
          <StatPill
            label="Playtime"
            value={formatDuration(game.playtime_seconds)}
            icon={<Clock size={14} />}
          />
          <StatPill
            label="Last played"
            value={formatRelative(game.last_played)}
            icon={<Calendar size={14} />}
          />
          <StatPill
            label="Size"
            value={formatBytes(game.install_size)}
            icon={<HardDrive size={14} />}
          />
        </div>

        <div>
          <label
            htmlFor="detail-args"
            className="mb-1.5 block text-xs font-semibold uppercase tracking-wider text-dim"
          >
            Launch arguments
          </label>
          <input
            id="detail-args"
            value={args}
            onChange={(e) => setArgs(e.target.value)}
            onBlur={commitArgs}
            onKeyDown={(e) => {
              if (e.key === "Enter") e.currentTarget.blur();
            }}
            placeholder="-dx12 -high"
            spellCheck={false}
            className="field numeric placeholder-dim"
          />
        </div>
      </div>

      <div className="shrink-0 space-y-2.5 border-t border-line bg-black/20 p-5">
        {isRunning && running && (
          <div className="flex items-center gap-3 rounded-lg border border-signal/25 bg-signal/[0.07] px-3.5 py-2.5">
            <div className="min-w-0 flex-1">
              <div className="text-xs font-semibold text-ink">Running</div>
              <div className="numeric text-[11px] text-muted">
                {formatDuration(running.seconds)} · PID {running.pid}
              </div>
            </div>
            <button
              type="button"
              className="btn-danger px-3 py-1.5 text-xs"
              onClick={() => void handleStop()}
            >
              <Square size={12} />
              Stop
            </button>
          </div>
        )}

        <button
          type="button"
          className="btn-primary h-12 w-full rounded-xl text-[13px] shadow-[0_16px_34px_-14px_rgba(255,93,93,0.75)]"
          onClick={() => void handlePlay()}
          disabled={isRunning}
        >
          {isRunning ? <Square size={14} /> : <Play size={15} />}
          {isRunning ? "Stop" : "Play"}
        </button>

        <div className="flex items-center gap-2.5">
          <button
            type="button"
            className="btn-ghost ml-auto text-red-400/75 hover:bg-red-500/10 hover:text-red-300"
            onClick={() => setConfirmRemove(true)}
          >
            <Trash2 size={14} />
            Remove
          </button>
        </div>
      </div>

      <AnimatePresence>
        {confirmRemove && (
          <Modal
            open={confirmRemove}
            onClose={() => setConfirmRemove(false)}
            title={`Remove ${game.name}?`}
          >
            <div className="space-y-4">
              <p className="text-sm leading-relaxed text-muted">
                This removes the game from your Redline library. The game files
                on disk are not touched.
              </p>
              <label className="flex cursor-pointer items-center gap-2.5 text-sm text-white/80">
                <input
                  type="checkbox"
                  checked={deleteCover}
                  onChange={(e) => setDeleteCover(e.target.checked)}
                  disabled={!game.cover_path}
                  className="h-4 w-4 accent-[#ff5d5d]"
                />
                Also delete Redline's cover copy
              </label>
              <div className="flex justify-end gap-2.5 pt-1">
                <button
                  type="button"
                  className="btn-secondary"
                  onClick={() => setConfirmRemove(false)}
                >
                  Cancel
                </button>
                <button
                  type="button"
                  className="btn-danger"
                  onClick={() => void handleRemove()}
                  disabled={removing}
                >
                  {removing ? (
                    <Loader2 size={14} className="animate-spin" />
                  ) : (
                    <Trash2 size={14} />
                  )}
                  Remove
                </button>
              </div>
            </div>
          </Modal>
        )}
      </AnimatePresence>
    </motion.aside>
  );
}
