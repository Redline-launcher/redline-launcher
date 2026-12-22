import { AnimatePresence, motion } from "framer-motion";
import {
  Calendar,
  Clock,
  Copy,
  FolderOpen,
  HardDrive,
  Loader2,
  Play,
  Plus,
  Square,
  Trash2,
  X,
  Zap,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api } from "../lib/ipc";
import { formatBytes, formatDuration, formatRelative } from "../lib/format";
import { useStore } from "../lib/store";
import type { BoostSettings, Game, GamePatch } from "../lib/types";
import CoverArt from "./CoverArt";
import BoostToggles from "./optimizer/BoostToggles";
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
          className="fixed inset-0 z-40 bg-black/55 -[2px]"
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
  const settings = useStore((s) => s.settings);
  const toast = useStore((s) => s.toast);

  const [name, setName] = useState(game.name);
  const [description, setDescription] = useState(game.description);
  const [args, setArgs] = useState(game.args);
  const [newTempDir, setNewTempDir] = useState("");
  const [confirmRemove, setConfirmRemove] = useState(false);
  const [deleteCover, setDeleteCover] = useState(false);
  const [removing, setRemoving] = useState(false);
  const [profile, setProfile] = useState<BoostSettings | null>(null);
  const [profileLoaded, setProfileLoaded] = useState(false);
  const [profileOpen, setProfileOpen] = useState(false);
  // Escape must cancel the rename, not let the blur handler save it.
  const nameCancelled = useRef(false);

  // Keep drafts in sync when the game changes underneath us (refresh, cover
  // change, switching games).
  useEffect(() => setName(game.name), [game.name]);
  useEffect(() => setDescription(game.description), [game.description]);
  useEffect(() => setArgs(game.args), [game.args]);

  // Per-game boost profile (null = the global profile).
  useEffect(() => {
    let cancelled = false;
    setProfileLoaded(false);
    api
      .getGameProfile(game.id)
      .then((p) => {
        if (!cancelled) {
          setProfile(p);
          setProfileLoaded(true);
        }
      })
      .catch(() => {
        if (!cancelled) setProfileLoaded(true);
      });
    return () => {
      cancelled = true;
    };
  }, [game.id]);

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

  const saveProfile = async (boost: BoostSettings) => {
    try {
      await api.saveGameProfile(game.id, boost);
      setProfile(boost);
      toast("success", "Game profile saved");
    } catch (err) {
      toast("error", errorMessage(err));
    }
  };

  const resetProfile = async () => {
    try {
      await api.clearGameProfile(game.id);
      setProfile(null);
      setProfileOpen(false);
      toast("info", "Back to the global profile");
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
      className="fixed inset-y-0 right-0 z-50 flex w-[460px] max-w-full flex-col border-l border-line-2 bg-panel shadow-2xl shadow-black/70"
      aria-label={`${game.name} details`}
    >
      {/* Cover banner: blurred art behind a framed icon */}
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
                nameCancelled.current = true;
                setName(game.name);
                e.currentTarget.blur();
              }
            }}
            className="-mx-1.5 w-[calc(100%+0.75rem)] rounded-lg border border-transparent bg-transparent px-1.5 py-0.5 text-xl font-semibold text-ink outline-none transition hover:border-line focus:border-[#ffffff]/60 focus:bg-panel-2"
          />
        </div>

        <div className="flex items-center gap-2">
          <span
            className={`chip shrink-0 ${
              game.source === "steam"
                ? "border-[#8ef0a6]/30 bg-[#8ef0a6]/10 text-[#8ef0a6]"
                : ""
            }`}
          >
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
            className="shrink-0 rounded-lg p-1.5 text-dim transition hover:bg-panel-2 hover:text-ink"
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

        <div>
          <div className="mb-1.5 text-xs font-semibold uppercase tracking-wider text-dim">
            Temp folders to clean
          </div>
          <div className="space-y-1.5">
            {game.temp_dirs.length === 0 && (
              <p className="text-xs text-dim">
                No extra temp folders. Add a game-specific cache folder to offer
                it to the cleaner.
              </p>
            )}
            {game.temp_dirs.map((dir) => (
              <div
                key={dir}
                className="flex items-center gap-2 rounded-lg border border-line bg-[#0c0d10] px-2.5 py-1.5"
              >
                <FolderOpen size={13} className="shrink-0 text-[#8ef0a6]" />
                <span
                  className="numeric min-w-0 flex-1 truncate text-xs text-muted"
                  title={dir}
                >
                  {dir}
                </span>
                <button
                  type="button"
                  aria-label={`Remove temp folder ${dir}`}
                  onClick={() => removeTempDir(dir)}
                  className="shrink-0 rounded p-0.5 text-dim transition hover:bg-panel-2 hover:text-red-300"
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
              className="field numeric min-w-0 flex-1 py-1.5 text-xs placeholder-dim"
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

        <div className="rounded-lg border border-white/[0.07] bg-white/[0.02] p-3.5">
          <div className="flex items-center gap-2">
            <span className="text-[11px] font-semibold uppercase tracking-[0.08em] text-white/60">
              Performance profile
            </span>
            <span className="chip">{profile ? "Custom" : "Global"}</span>
          </div>
          <p className="mt-1 text-[11px] leading-relaxed text-white/40">
            {profile
              ? "This game uses its own boost settings whenever it is launched from Redline."
              : "This game uses the global boost profile."}
          </p>
          {profileLoaded && (
            <div className="mt-2.5 flex flex-wrap gap-2">
              <button
                type="button"
                className="btn-secondary h-7 px-3 py-0 text-[11px]"
                onClick={() => setProfileOpen(true)}
              >
                {profile ? "Edit profile" : "Create custom profile"}
              </button>
              {profile && (
                <button
                  type="button"
                  className="btn-ghost h-7 px-2 text-[11px]"
                  onClick={() => void resetProfile()}
                >
                  Reset to global
                </button>
              )}
            </div>
          )}
        </div>
      </div>

      {/* Footer actions */}
      <div className="shrink-0 space-y-2.5 border-t border-line bg-black/20 p-5">
        {isRunning && running && (
          <div className="flex items-center gap-3 rounded-lg border border-[#8ef0a6]/25 bg-[#8ef0a6]/[0.07] px-3.5 py-2.5">
            <span className="relative flex h-2.5 w-2.5 shrink-0">
              <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-[#8ef0a6] opacity-70" />
              <span className="relative inline-flex h-2.5 w-2.5 rounded-full bg-[#8ef0a6]" />
            </span>
            <div className="min-w-0 flex-1">
              <div className="text-xs font-semibold text-ink">
                Running
                {running.boosted && (
                  <span className="ml-2 rounded-full bg-[#ffffff]/25 px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-[#ffffff]">
                    Boosted
                  </span>
                )}
              </div>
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
          onClick={() => void handleBoostAndLaunch()}
          disabled={isRunning || busy}
        >
          {isLaunching ? (
            <Loader2 size={16} className="animate-spin" />
          ) : (
            <Play size={16} />
          )}
          {isLaunching ? "Boosting & launching..." : "Play"}
        </button>

        <div className="flex items-center gap-2.5">
          <button
            type="button"
            className="btn-secondary flex-1"
            onClick={() => void handleLaunch()}
            disabled={isRunning || busy}
            title="Launch the game without applying the boost profile"
          >
            <Zap size={14} />
            No boost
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
        <p className="text-center text-[11px] text-dim">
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
              <p className="text-sm leading-relaxed text-ink/65">
                This removes the game from your Redline library. The game files
                on disk are not touched.
              </p>
              <label className="flex cursor-pointer items-center gap-2.5 text-sm text-ink/80">
                <input
                  type="checkbox"
                  checked={deleteCover}
                  onChange={(e) => setDeleteCover(e.target.checked)}
                  disabled={!game.cover_path}
                  className="h-4 w-4 accent-[#ffffff]"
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

      <Modal
        open={profileOpen}
        onClose={() => setProfileOpen(false)}
        title={`Boost profile - ${game.name}`}
        wide
      >
        {settings ? (
          <>
            <BoostToggles
              settings={{ ...settings, boost: profile ?? settings.boost }}
              onSave={(next) => void saveProfile(next.boost)}
            />
            <div className="mt-4 flex justify-end">
              <button
                type="button"
                className="btn-secondary"
                onClick={() => setProfileOpen(false)}
              >
                Close
              </button>
            </div>
          </>
        ) : (
          <p className="text-sm text-white/40">Settings are still loading.</p>
        )}
      </Modal>
    </motion.aside>
  );
}
