// Launcher updates from the GitHub Releases of this repository (electron-updater).
import { app, BrowserWindow } from 'electron';
import { autoUpdater } from 'electron-updater';
import type { UpdateState } from '../shared/types';

let state: UpdateState = { status: 'idle' };
let started = false;
let currentVersion: string | undefined;

function send(next: UpdateState): void {
  state = next;
  if (next.version) currentVersion = next.version;
  for (const win of BrowserWindow.getAllWindows()) {
    if (!win.isDestroyed()) win.webContents.send('updater-state', state);
  }
}

export function updaterState(): UpdateState {
  return state;
}

export function startUpdater(): void {
  if (started) return;
  started = true;
  if (!app.isPackaged) {
    send({ status: 'dev' });
    return;
  }
  autoUpdater.autoDownload = true;
  autoUpdater.autoInstallOnAppQuit = true;
  autoUpdater.on('checking-for-update', () => send({ status: 'checking' }));
  autoUpdater.on('update-available', (info) => {
    currentVersion = info.version;
    send({ status: 'available', version: info.version });
  });
  autoUpdater.on('update-not-available', () => send({ status: 'up-to-date' }));
  autoUpdater.on('download-progress', (progress) =>
    send({ status: 'downloading', version: currentVersion, percent: progress.percent }),
  );
  autoUpdater.on('update-downloaded', (info) => send({ status: 'downloaded', version: info.version }));
  autoUpdater.on('error', (error) => send({ status: 'error', message: error.message }));
  setTimeout(() => void checkForUpdates(), 4000);
}

export async function checkForUpdates(): Promise<UpdateState> {
  if (!app.isPackaged) {
    send({ status: 'dev' });
    return state;
  }
  send({ status: 'checking' });
  try {
    await autoUpdater.checkForUpdates();
  } catch (error) {
    send({ status: 'error', message: error instanceof Error ? error.message : String(error) });
  }
  return state;
}

export function installUpdate(): void {
  if (state.status === 'downloaded') autoUpdater.quitAndInstall(false, true);
}
