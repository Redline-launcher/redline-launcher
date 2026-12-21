import { AnimatePresence, motion } from "framer-motion";
import {
  Calendar,
  Clock,
  Copy,
  FolderOpen,
  HardDrive,
  Image as ImageIcon,
  Loader2,
  Play,
  Plus,
  Square,
  Trash2,
  X,
  Zap,
} from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../lib/ipc";
import { formatBytes, formatDuration, formatRelative } from "../lib/format";
import { useStore } from "../lib/store";
import type { Game, GamePatch } from "../lib/types";
import CoverArt from "./CoverArt";
import Modal from "./Modal";
import StatPill from "./StatPill";

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

/** Right-hand slide-over for the selected game. Rendered for the whole app
 *  lifetime; the panel itself only exists in the tree while a game is open. */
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
          className="fixed inset-0 z-40 bg-black/55 backdrop-blur-[2px]"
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
  const runningMap = useStore((s) => s.running);
  const games = useStore((s) => s.games);
  const launching = useStore((s) => s.launching);
  const refreshGames = useStore((s) => s.refreshGames);
  const selectGame = useStore((s) => s.selectGame);
  const setLaunching = useStore((s) => s.setLaunching);
  const resetCacheFlow = useStore((s) => s.resetCacheFlow);
  const toast = useStore((s) => s.toast);

  const [name, setName] = useState(game.name);
  const [description, setDescription] = useState(game.description);
  const [args, setArgs] = useState(game.args);
  const [newTempDir, setNewTempDir] = useState("");
  const [confirmRemove, setConfirmRemove] = useState(false);
  const [deleteCover, setDeleteCover] = useState(false);
  const [changingCover, setChangingCover] = useState(false);
  const [removing, setRemoving] = useState(false);

  // Keep drafts in sync when the game changes underneath us (refresh, cover
  // change, switching games).
  useEffect(() => setName(game.name), [game.name]);
  useEffect(() => setDescription(game.description), [game.description]);
  useEffect(() => setArgs(game.args), [game.args]);

  const savePatch = async (patch: GamePatch) => {
    try {
      await api.updateGame(game.id, patch);
      await refreshGames();
      return true;
    } catch (err) {
      toast("error", errorMessage(err));
      await refreshGames();
      return false;
    }
  };

  const commitName = () => {
    const trimmed = name.trim();
    if (!trimmed || trimmed === game.name) {
      setName(game.name);
      return;
    }
    void savePatch({ name: trimmed });
  };

  const commitDescription = () => {
    if (description !== game.description) {
      void savePatch({ description });
    }
  };

  const commitArgs = () => {
    if (args !== game.args) {
      void savePatch({ args });
    }
  };

  const addTempDir = () => {
    const dir = newTempDir.trim();
    setNewTempDir("");
    if (!dir) return;
    if (game.temp_dirs.some((d) => d.toLowerCase() === dir.toLowerCase())) {
      return;
    }
    void savePatch({ temp_dirs: [...game.temp_dirs, dir] });
  };

  const removeTempDir = (dir: string) => {
    void savePatch({ temp_dirs: game.temp_dirs.filter((d) => d !== dir) });
  };

  const copyInstallDir = async () => {
    const text = game.install_dir || game.exe_path;
    try {
      await navigator.clipboard.writeText(text);
      toast("success", "Path copied to clipboard");
    } catch {
      toast("error", "Could not copy the path to the clipboard");
    }
  };

  const handleChangeCover = async () => {
    setChangingCover(true);
    try {
      const updated = await api.setCoverViaDialog(game.id);
      if (updated) {
        await refreshGames();
        toast("success", "Cover updated");
      }
    } catch (err) {
      toast("error", errorMessage(err));
    } finally {
      setChangingCover(false);
    }
  };

  const handleBoostAndLaunch = async () => {
    const occupied = Object.values(runningMap).find(
      (r) => r.game_id !== game.id && r.boosted
    );
    if (occupied) {
      const other = games.find((g) => g.id === occupied.game_id);
      toast(
        "error",
        `${other?.name ?? "Another game"} is already running with a boost active — stop it first`
      );
      return;
    }
    setLaunching(game.id);
    try {
      await api.boostAndLaunch(game.id);
      // On success the `game:started` event clears `launching`.
    } catch (err) {
      setLaunching(null);
      const message = errorMessage(err);
      if (message === "launch cancelled") {
        toast("info", "Launch cancelled");
      } else {
        toast("error", message);
      }
      resetCacheFlow();
    }
  };

  const handleLaunch = async () => {
    setLaunching(game.id);
    try {
      await api.launchGame(game.id);
    } catch (err) {
      setLaunching(null);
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
  const isLaunching = launching === game.id;
  const busy = launching !== null;
  const installDir = game.install_dir || game.exe_path;

  return (
    <motion.aside
      initial={{ x: "100%" }}
      animate={{ x: 0 }}
      exit={{ x: "100%" }}
      transition={{ type: "spring", stiffness: 320, damping: 34 }}
      className="fixed inset-y-0 right-0 z-50 flex w-[460px] max-w-full flex-col border-l border-white/10 bg-[#0b0d13]/95 shadow-2xl shadow-black/70 backdrop-blur-2xl"
      aria-label={`${game.name} details`}
    >
      {/* Cover banner */}
      <div className="relative h-44 shrink-0 overflow-hidden">
        <CoverArt game={game} />
        <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-[#0b0d13] via-[#0b0d13]/30 to-black/40" />
        <button
          type="button"
          aria-label="Close details"
          onClick={onClose}
          className="absolute right-3 top-3 rounded-full border border-white/10 bg-black/50 p-1.5 text-white/75 backdrop-blur transition hover:bg-black/80 hover:text-white"
        >
          <X size={16} />
        </button>
        <button
          type="button"
          onClick={() => void handleChangeCover()}
          disabled={changingCover}
          className="btn-secondary absolute bottom-3 right-3 px-3 py-1.5 text-xs"
        >
          {changingCover ? (
            <Loader2 size={13} className="animate-spin" />
          ) : (
            <ImageIcon size={13} />
          )}
          Change cover
        </button>
      </div>

      {/* Scrollable content */}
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
                setName(game.name);
                e.currentTarget.blur();
              }
            }}
            className="-mx-1.5 w-[calc(100%+0.75rem)] rounded-lg border border-transparent bg-transparent px-1.5 py-0.5 text-xl font-semibold text-white outline-none transition hover:border-white/10 focus:border-[#7c5cff]/60 focus:bg-white/[0.04]"
          />
        </div>

        <div className="flex items-center gap-2">
          <span
            className={`chip shrink-0 ${
              game.source === "steam"
                ? "border-[#22d3ee]/30 bg-[#22d3ee]/10 text-[#67e8f9]"
                : ""
            }`}
          >
            {game.source === "steam" ? "Steam" : "Manual"}
          </span>
          <span
            className="numeric min-w-0 flex-1 truncate text-xs text-white/45"
            title={installDir}
          >
            {installDir}
          </span>
          <button
            type="button"
            aria-label="Copy install path"
            title="Copy install path"
            onClick={() => void copyInstallDir()}
            className="shrink-0 rounded-lg p-1.5 text-white/45 transition hover:bg-white/10 hover:text-white"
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
            className="mb-1.5 block text-xs font-semibold uppercase tracking-wider text-white/45"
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
            className="field numeric placeholder-white/25"
          />
        </div>

        <div>
          <div className="mb-1.5 text-xs font-semibold uppercase tracking-wider text-white/45">
            Temp folders to clean
          </div>
          <div className="space-y-1.5">
            {game.temp_dirs.length === 0 && (
              <p className="text-xs text-white/35">
                No extra temp folders. Add a game-specific cache folder to offer
                it to the cleaner.
              </p>
            )}
            {game.temp_dirs.map((dir) => (
              <div
                key={dir}
                className="flex items-center gap-2 rounded-lg border border-white/[0.06] bg-white/[0.03] px-2.5 py-1.5"
              >
                <FolderOpen size={13} className="shrink-0 text-[#67e8f9]" />
                <span
                  className="numeric min-w-0 flex-1 truncate text-xs text-white/75"
                  title={dir}
                >
                  {dir}
                </span>
                <button
                  type="button"
                  aria-label={`Remove temp folder ${dir}`}
                  onClick={() => removeTempDir(dir)}
                  className="shrink-0 rounded p-0.5 text-white/40 transition hover:bg-white/10 hover:text-red-300"
                >
                  <X size={13} />
                </button>
              </div>
            ))}
          </div>
          <div className="mt-2 flex gap-2">
            <input
              value={newTempDir}
              onChange={(e) => setNewTempDir(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  addTempDir();
                }
              }}
              placeholder="Add folder, e.g. %LOCALAPPDATA%\MyGame\Cache"
              aria-label="Add temp folder"
              spellCheck={false}
              className="field numeric min-w-0 flex-1 py-1.5 text-xs placeholder-white/25"
            />
            <button
              type="button"
              className="btn-secondary px-3 py-1.5 text-xs"
              onClick={addTempDir}
              disabled={newTempDir.trim() === ""}
            >
              <Plus size={13} />
              Add
            </button>
          </div>
        </div>
      </div>

      {/* Footer actions */}
      <div className="shrink-0 space-y-2.5 border-t border-white/[0.07] bg-black/20 p-5">
        {isRunning && running && (
          <div className="flex items-center gap-3 rounded-xl border border-[#22d3ee]/25 bg-[#22d3ee]/[0.07] px-3.5 py-2.5">
            <span className="relative flex h-2.5 w-2.5 shrink-0">
              <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-[#22d3ee] opacity-70" />
              <span className="relative inline-flex h-2.5 w-2.5 rounded-full bg-[#22d3ee]" />
            </span>
            <div className="min-w-0 flex-1">
              <div className="text-xs font-semibold text-white">
                Running
                {running.boosted && (
                  <span className="ml-2 rounded-full bg-[#7c5cff]/25 px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-[#c4b5fd]">
                    Boosted
                  </span>
                )}
              </div>
              <div className="numeric text-[11px] text-white/50">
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
          className="btn-primary w-full py-2.5"
          onClick={() => void handleBoostAndLaunch()}
          disabled={isRunning || busy}
        >
          {isLaunching ? (
            <Loader2 size={16} className="animate-spin" />
          ) : (
            <Zap size={16} />
          )}
          {isLaunching ? "Boosting & launching..." : "Boost & Launch"}
        </button>

        <div className="flex items-center gap-2.5">
          <button
            type="button"
            className="btn-secondary flex-1"
            onClick={() => void handleLaunch()}
            disabled={isRunning || busy}
          >
            <Play size={14} />
            Launch
          </button>
          <button
            type="button"
            className="btn-ghost ml-auto text-red-400/75 hover:bg-red-500/10 hover:text-red-300"
            onClick={() => setConfirmRemove(true)}
          >
            <Trash2 size={14} />
            Remove
          </button>
        </div>
        <p className="text-center text-[11px] text-white/35">
          Boost applies your enabled profile steps, launches the game, then
          stays active until the game exits.
        </p>
      </div>

      <AnimatePresence>
        {confirmRemove && (
          <Modal
            open={confirmRemove}
            onClose={() => setConfirmRemove(false)}
            title={`Remove ${game.name}?`}
          >
            <div className="space-y-4">
              <p className="text-sm leading-relaxed text-white/65">
                This removes the game from your Redline library. The game files
                on disk are not touched.
              </p>
              <label className="flex cursor-pointer items-center gap-2.5 text-sm text-white/80">
                <input
                  type="checkbox"
                  checked={deleteCover}
                  onChange={(e) => setDeleteCover(e.target.checked)}
                  disabled={!game.cover_path}
                  className="h-4 w-4 accent-[#7c5cff]"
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
