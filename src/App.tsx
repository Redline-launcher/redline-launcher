import { listen } from "@tauri-apps/api/event";
import { useEffect } from "react";
import GameDetail from "./components/GameDetail";
import LaunchProgressModal from "./components/LaunchProgressModal";
import TitleBar from "./components/TitleBar";
import Toasts from "./components/Toasts";
import UpdateModal from "./components/UpdateModal";
import NavRail from "./components/NavRail";
import BenchmarkView from "./views/BenchmarkView";
import DashboardView from "./views/DashboardView";
import LibraryView from "./views/LibraryView";
import MonitorView from "./views/MonitorView";
import OptimizerView from "./views/OptimizerView";
import SettingsView from "./views/SettingsView";
import StatsView from "./views/StatsView";
import { formatDuration } from "./lib/format";
import { useStore } from "./lib/store";
import type {
  BoostStepEvent,
  CacheProgressEvent,
  CacheResult,
  GameExitedEvent,
  GameStartedEvent,
  GameTickEvent,
  HelperStatusEvent,
  LibraryChangedEvent,
} from "./lib/types";

export default function App() {
  const view = useStore((s) => s.view);
  const cacheModalOpen = useStore(
    (s) => s.launching !== null && Boolean(s.settings?.boost.cache_before_launch)
  );

  useEffect(() => {
    let disposed = false;
    const unlisteners: Array<() => void> = [];

    const store = useStore.getState();
    void store.refreshGames();
    void store.refreshRunning();
    void store.refreshSettings();
    void store.refreshReport();

    const subscribe = async () => {
      const register = async <T,>(
        event: string,
        handler: (payload: T) => void
      ) => {
        const unlisten = await listen<T>(event, (e) => handler(e.payload));
        if (disposed) unlisten();
        else unlisteners.push(unlisten);
      };

      await register<GameStartedEvent>("game:started", (p) => {
        const s = useStore.getState();
        useStore.setState({
          running: {
            ...s.running,
            [p.game_id]: {
              game_id: p.game_id,
              pid: p.pid,
              seconds: 0,
              boosted: p.boosted,
            },
          },
          launching: s.launching === p.game_id ? null : s.launching,
          // Steps belong to one launch; drop the previous launch's list.
          boostSteps: [],
        });
      });

      await register<GameTickEvent>("game:tick", (p) => {
        const s = useStore.getState();
        const current = s.running[p.game_id];
        if (!current) return;
        useStore.setState({
          running: {
            ...s.running,
            [p.game_id]: { ...current, seconds: p.seconds },
          },
        });
      });

      await register<GameExitedEvent>("game:exited", (p) => {
        const s = useStore.getState();
        const running = { ...s.running };
        delete running[p.game_id];
        useStore.setState({ running });
        const game = s.games.find((g) => g.id === p.game_id);
        const name = game?.name ?? "Game";
        s.toast("info", `${name} exited — played ${formatDuration(p.seconds)}`);
        void s.refreshGames();
      });

      await register<LibraryChangedEvent>("library:changed", () => {
        void useStore.getState().refreshGames();
      });

      await register<BoostStepEvent>("boost:step", (p) => {
        const s = useStore.getState();
        // Bounded: nothing renders the full history, and a long session must
        // not grow this list forever.
        useStore.setState({ boostSteps: [...s.boostSteps, p].slice(-200) });
        if (p.status === "failed") {
          s.toast("error", `Boost failed at ${p.step}: ${p.detail}`);
        } else if (p.status === "warning") {
          s.toast("info", `Boost warning at ${p.step}: ${p.detail}`);
        }
      });

      await register<HelperStatusEvent>("helper:status", () => {
        void useStore.getState().refreshReport();
      });

      await register<CacheProgressEvent>("cache:progress", (p) => {
        useStore.setState({ cacheProgress: p });
      });

      await register<CacheResult>("cache:done", (p) => {
        useStore.setState({ cacheResult: p, cacheProgress: null });
      });
    };

    void subscribe();

    return () => {
      disposed = true;
      for (const unlisten of unlisteners) unlisten();
    };
  }, []);

  return (
    <div className="flex h-screen flex-col">
      <TitleBar />
      <div className="flex min-h-0 flex-1">
        <NavRail />
        <main className="min-w-0 flex-1 overflow-y-auto px-7 py-5">
          {view === "dashboard" ? (
            <DashboardView />
          ) : view === "library" || view === "favorites" ? (
            <LibraryView favoritesOnly={view === "favorites"} />
          ) : view === "stats" ? (
            <StatsView />
          ) : view === "monitor" ? (
            <MonitorView />
          ) : view === "benchmark" ? (
            <BenchmarkView />
          ) : view === "optimizer" ? (
            <OptimizerView />
          ) : (
            <SettingsView />
          )}
        </main>
        <Toasts />
      </div>
      <GameDetail />
      <LaunchProgressModal open={cacheModalOpen} />
      <UpdateModal />
    </div>
  );
}
