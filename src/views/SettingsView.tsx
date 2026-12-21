import {
  FolderOpen,
  FolderPlus,
  Gamepad2,
  Loader2,
  RefreshCw,
  ShieldCheck,
  X,
} from "lucide-react";
import { useState } from "react";
import type { ReactNode } from "react";
import Toggle from "../components/Toggle";
import { api } from "../lib/ipc";
import { useStore } from "../lib/store";

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

function Section({
  title,
  description,
  children,
  actions,
}: {
  title: string;
  description?: string;
  children?: ReactNode;
  actions?: ReactNode;
}) {
  return (
    <section className="glass p-5">
      <div className="flex items-start justify-between gap-4">
        <div className="min-w-0">
          <h2 className="text-lg font-semibold tracking-tight text-ink">
            {title}
          </h2>
          {description && (
            <p className="mt-0.5 text-xs leading-relaxed text-dim">
              {description}
            </p>
          )}
        </div>
        {actions}
      </div>
      {children && <div className="mt-4">{children}</div>}
    </section>
  );
}

function ToggleRow({
  title,
  description,
  checked,
  onChange,
}: {
  title: string;
  description: string;
  checked: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <div className="flex items-center justify-between gap-4 border-b border-line py-3 last:border-b-0">
      <div className="min-w-0">
        <div className="text-sm font-medium text-ink">{title}</div>
        <p className="mt-0.5 text-xs text-dim">{description}</p>
      </div>
      <Toggle checked={checked} onChange={onChange} label={title} />
    </div>
  );
}

function Chip({
  label,
  onRemove,
  mono = false,
}: {
  label: string;
  onRemove: () => void;
  mono?: boolean;
}) {
  return (
    <span
      className={`inline-flex max-w-full items-center gap-1 rounded-full border border-line bg-panel-2 px-2.5 py-1 text-[11px] text-muted ${
        mono ? "numeric" : ""
      }`}
    >
      <span className="truncate" title={label}>
        {label}
      </span>
      <button
        type="button"
        aria-label={`Remove ${label}`}
        onClick={onRemove}
        className="shrink-0 rounded-full p-0.5 text-dim transition hover:bg-panel-2 hover:text-red-300"
      >
        <X size={11} />
      </button>
    </span>
  );
}

export default function SettingsView() {
  const settings = useStore((s) => s.settings);
  const report = useStore((s) => s.report);
  const saveSettings = useStore((s) => s.saveSettings);
  const refreshSettings = useStore((s) => s.refreshSettings);
  const refreshReport = useStore((s) => s.refreshReport);
  const refreshGames = useStore((s) => s.refreshGames);
  const toast = useStore((s) => s.toast);

  const [scanning, setScanning] = useState(false);
  const [enabling, setEnabling] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [picking, setPicking] = useState(false);

  if (!settings) {
    return (
      <div className="glass p-6 text-sm text-dim">Loading settings...</div>
    );
  }

  const update = (patch: Partial<typeof settings>) => {
    void saveSettings({ ...settings, ...patch });
  };

  const handleScanSteam = async () => {
    setScanning(true);
    try {
      const summary = await api.scanSteam();
      toast(
        "success",
        `Steam scan: ${summary.found} found, ${summary.added} added, ${summary.updated} updated, ${summary.skipped} skipped`
      );
      void refreshGames();
    } catch (err) {
      toast("error", errorMessage(err));
    } finally {
      setScanning(false);
    }
  };

  const handleEnableHelper = async () => {
    setEnabling(true);
    try {
      const ok = await api.ensureHelper();
      if (ok) toast("success", "Admin helper connected");
      else toast("error", "The admin helper could not be started");
    } catch (err) {
      toast("error", errorMessage(err));
    } finally {
      setEnabling(false);
      void refreshReport();
    }
  };

  const handleRefreshReport = async () => {
    setRefreshing(true);
    try {
      await refreshReport();
    } finally {
      setRefreshing(false);
    }
  };

  const handleAddFolder = async () => {
    setPicking(true);
    try {
      const picked = await api.pickWatchedFolder();
      if (picked) void refreshSettings();
    } catch (err) {
      toast("error", errorMessage(err));
    } finally {
      setPicking(false);
    }
  };

  const removeIgnoredApp = (appid: string) => {
    update({
      steam_ignored_appids: settings.steam_ignored_appids.filter(
        (a) => a !== appid
      ),
    });
  };

  const removeWatchedFolder = (folder: string) => {
    update({
      watched_folders: settings.watched_folders.filter((f) => f !== folder),
    });
  };

  return (
    <div className="flex max-w-4xl flex-col gap-5 pb-6">
      <header>
        <div className="label">Module 04 / Configuration</div>
        <h1 className="mt-1 text-[30px] font-bold uppercase leading-none tracking-[0.06em] text-ink">
          Settings
        </h1>
        <p className="mt-2 text-[12.5px] text-muted">
          General behavior, Steam library, and watched folders.
        </p>
      </header>

      {/* General */}
      <Section title="General">
        <div className="-my-3">
          <ToggleRow
            title="Close button hides to tray"
            description="Keep Redline running in the notification area when the window closes."
            checked={settings.minimize_to_tray}
            onChange={(v) => update({ minimize_to_tray: v })}
          />
          <ToggleRow
            title="Show favorites in the tray menu"
            description="Quick-launch favorite games straight from the tray icon."
            checked={settings.tray_quick_launch}
            onChange={(v) => update({ tray_quick_launch: v })}
          />
          <ToggleRow
            title="Start Redline when I sign in"
            description="Launch Redline minimized to the tray at sign-in."
            checked={settings.startup_with_windows}
            onChange={(v) => update({ startup_with_windows: v })}
          />
        </div>

        <div className="mt-4 flex flex-wrap items-center gap-2.5 border-t border-line pt-4">
          <div className="flex min-w-0 flex-1 items-center gap-2 text-xs text-muted">
            <ShieldCheck
              size={14}
              className={
                report?.helper_connected ? "text-signal" : "text-dim"
              }
            />
            <span>
              Admin helper:{" "}
              {report?.helper_connected ? (
                <span className="font-medium text-signal">Connected</span>
              ) : (
                <span className="text-dim">Not connected</span>
              )}
            </span>
          </div>
          <button
            type="button"
            className="btn-secondary px-3 py-1.5 text-xs"
            onClick={() => void handleEnableHelper()}
            disabled={enabling || Boolean(report?.helper_connected)}
          >
            {enabling ? (
              <Loader2 size={13} className="animate-spin" />
            ) : (
              <ShieldCheck size={13} />
            )}
            Enable admin helper
          </button>
          <button
            type="button"
            className="btn-secondary px-3 py-1.5 text-xs"
            onClick={() => void api.openDataFolder()}
          >
            <FolderOpen size={13} />
            Open data folder
          </button>
          <button
            type="button"
            className="btn-secondary px-3 py-1.5 text-xs"
            onClick={() => void handleRefreshReport()}
            disabled={refreshing}
          >
            <RefreshCw size={13} className={refreshing ? "animate-spin" : ""} />
            Refresh system report
          </button>
        </div>
      </Section>

      {/* Steam */}
      <Section
        title="Steam"
        description="Redline only reads Steam's library folders to find installed games."
        actions={
          <button
            type="button"
            className="btn-primary shrink-0 px-3 py-1.5 text-xs"
            onClick={() => void handleScanSteam()}
            disabled={scanning}
          >
            {scanning ? (
              <Loader2 size={13} className="animate-spin" />
            ) : (
              <Gamepad2 size={14} />
            )}
            Scan Steam library
          </button>
        }
      >
        <div className="text-[11px] font-semibold uppercase tracking-wider text-dim">
          Ignored apps
        </div>
        {settings.steam_ignored_appids.length === 0 ? (
          <p className="mt-1.5 text-xs text-dim">Nothing ignored.</p>
        ) : (
          <>
            <div className="mt-2 flex flex-wrap gap-1.5">
              {settings.steam_ignored_appids.map((appid) => (
                <Chip
                  key={appid}
                  label={appid}
                  mono
                  onRemove={() => removeIgnoredApp(appid)}
                />
              ))}
            </div>
            <p className="mt-2 text-[11px] text-dim">
              Removing an appid only makes the next scan reconsider it.
            </p>
          </>
        )}
      </Section>

      {/* Watched folders */}
      <Section
        title="Watched folders"
        description="New .exe files that appear in these folders are added to your library automatically."
        actions={
          <button
            type="button"
            className="btn-secondary shrink-0 px-3 py-1.5 text-xs"
            onClick={() => void handleAddFolder()}
            disabled={picking}
          >
            {picking ? (
              <Loader2 size={13} className="animate-spin" />
            ) : (
              <FolderPlus size={13} />
            )}
            Add folder
          </button>
        }
      >
        {settings.watched_folders.length === 0 ? (
          <p className="text-xs text-dim">No folders watched yet.</p>
        ) : (
          <ul className="space-y-1.5">
            {settings.watched_folders.map((folder) => (
              <li
                key={folder}
                className="flex items-center gap-3 rounded-[3px] border border-line bg-[#0c0d10] px-3 py-2"
              >
                <FolderOpen size={14} className="shrink-0 text-[#f2b544]" />
                <span
                  className="numeric min-w-0 flex-1 truncate text-xs text-muted"
                  title={folder}
                >
                  {folder}
                </span>
                <button
                  type="button"
                  aria-label={`Stop watching ${folder}`}
                  onClick={() => removeWatchedFolder(folder)}
                  className="shrink-0 rounded-full p-1 text-dim transition hover:bg-panel-2 hover:text-red-300"
                >
                  <X size={13} />
                </button>
              </li>
            ))}
          </ul>
        )}
      </Section>
    </div>
  );
}
