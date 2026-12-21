// Global client-side state (zustand). Backend data is refreshed through the
// `refresh*` actions; events from Rust are folded in by `App.tsx`.
import { create } from "zustand";
import { api } from "./ipc";
import type {
  BoostStepEvent,
  CachePlan,
  CacheProgressEvent,
  CacheResult,
  Game,
  Layout,
  RunningInfo,
  Settings,
  SortKey,
  SystemReport,
  Toast,
  ToastKind,
  View,
} from "./types";

export interface AppStore {
  view: View;
  games: Game[];
  running: Record<number, RunningInfo>;
  settings: Settings | null;
  report: SystemReport | null;
  selectedGameId: number | null;
  search: string;
  sort: SortKey;
  layout: Layout;
  toasts: Toast[];
  cachePlan: CachePlan | null;
  cacheProgress: CacheProgressEvent | null;
  cacheResult: CacheResult | null;
  launching: number | null;
  boostSteps: BoostStepEvent[];

  setView: (view: View) => void;
  setSearch: (search: string) => void;
  setSort: (sort: SortKey) => void;
  setLayout: (layout: Layout) => void;
  setCacheProgress: (progress: CacheProgressEvent | null) => void;
  pushBoostStep: (step: BoostStepEvent) => void;
  refreshGames: () => Promise<void>;
  refreshRunning: () => Promise<void>;
  refreshSettings: () => Promise<void>;
  refreshReport: () => Promise<void>;
  saveSettings: (next: Settings) => Promise<void>;
  selectGame: (id: number | null) => void;
  toast: (kind: ToastKind, message: string) => number;
  dismissToast: (id: number) => void;
  setCachePlan: (plan: CachePlan | null) => void;
  setCacheResult: (result: CacheResult | null) => void;
  resetCacheFlow: () => void;
  setLaunching: (id: number | null) => void;
}

let nextToastId = 1;

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

export const useStore = create<AppStore>()((set, get) => ({
  view: "library",
  games: [],
  running: {},
  settings: null,
  report: null,
  selectedGameId: null,
  search: "",
  sort: "name",
  layout: "grid",
  toasts: [],
  cachePlan: null,
  cacheProgress: null,
  cacheResult: null,
  launching: null,
  boostSteps: [],

  setView: (view) => set({ view }),
  setSearch: (search) => set({ search }),
  setSort: (sort) => set({ sort }),
  setLayout: (layout) => set({ layout }),
  setCacheProgress: (progress) => set({ cacheProgress: progress }),
  pushBoostStep: (step) => set({ boostSteps: [...get().boostSteps, step] }),

  refreshGames: async () => {
    try {
      const games = await api.listGames();
      set({ games });
    } catch (err) {
      get().toast("error", errorMessage(err));
    }
  },

  refreshRunning: async () => {
    try {
      const list = await api.runningGames();
      const running: Record<number, RunningInfo> = {};
      for (const info of list) running[info.game_id] = info;
      set({ running });
    } catch (err) {
      get().toast("error", errorMessage(err));
    }
  },

  refreshSettings: async () => {
    try {
      const settings = await api.getSettings();
      set({ settings });
    } catch (err) {
      get().toast("error", errorMessage(err));
    }
  },

  refreshReport: async () => {
    try {
      const report = await api.getSystemReport();
      set({ report });
    } catch (err) {
      get().toast("error", errorMessage(err));
    }
  },

  saveSettings: async (next) => {
    const previous = get().settings;
    set({ settings: next });
    try {
      const saved = await api.saveSettings(next);
      set({ settings: saved });
    } catch (err) {
      set({ settings: previous });
      get().toast("error", errorMessage(err));
    }
  },

  selectGame: (id) => set({ selectedGameId: id }),

  toast: (kind, message) => {
    const id = nextToastId++;
    set({ toasts: [...get().toasts, { id, kind, message }] });
    return id;
  },

  dismissToast: (id) =>
    set({ toasts: get().toasts.filter((t) => t.id !== id) }),

  setCachePlan: (plan) => set({ cachePlan: plan }),
  setCacheResult: (result) => set({ cacheResult: result }),
  resetCacheFlow: () =>
    set({ cachePlan: null, cacheProgress: null, cacheResult: null }),
  setLaunching: (id) => set({ launching: id }),
}));
