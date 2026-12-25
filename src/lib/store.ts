// Global client-side state (zustand). Backend data is refreshed through the
// `refresh*` actions; events from Rust are folded in by `App.tsx`.
import { create } from "zustand";
import { api, errorMessage } from "./ipc";
import type {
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

  setView: (view: View) => void;
  setSearch: (search: string) => void;
  setSort: (sort: SortKey) => void;
  setLayout: (layout: Layout) => void;
  refreshGames: () => Promise<void>;
  refreshRunning: () => Promise<void>;
  refreshSettings: () => Promise<void>;
  refreshReport: () => Promise<void>;
  saveSettings: (next: Settings) => Promise<void>;
  selectGame: (id: number | null) => void;
  toast: (kind: ToastKind, message: string) => number;
  dismissToast: (id: number) => void;
}

let nextToastId = 1;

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

  setView: (view) => set({ view }),
  setSearch: (search) => set({ search }),
  setSort: (sort) => set({ sort }),
  setLayout: (layout) => set({ layout }),

  refreshGames: async () => {
    try {
      set({ games: await api.listGames() });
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
      set({ settings: await api.getSettings() });
    } catch (err) {
      get().toast("error", errorMessage(err));
    }
  },

  refreshReport: async () => {
    try {
      set({ report: await api.getSystemReport() });
    } catch (err) {
      get().toast("error", errorMessage(err));
    }
  },

  saveSettings: async (next) => {
    const previous = get().settings;
    set({ settings: next });
    try {
      set({ settings: await api.saveSettings(next) });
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
}));
