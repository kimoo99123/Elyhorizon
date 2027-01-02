// Einstiegspunkt des Launchers: Fenster erstellen und die Oberfläche mit dem Kern verbinden.
import { app, BrowserWindow, dialog, ipcMain, shell } from 'electron';
import { appendFile, mkdir, readFile, stat } from 'node:fs/promises';
import os from 'node:os';
import { join } from 'node:path';
import { LocalizedError, translate } from '../shared/i18n';
import type { CosmeticSlot, ProjectType, SearchParams, Settings } from '../shared/types';
import { LAUNCHER_VERSION } from '../core/http';
import { isSkinPng, isWorkerSkinPng } from '../core/skinPng';
import { instanceDir, openInstance } from '../core/instances';
import { search, shadersSupported } from '../core/modrinth';
import { accountsState, addOffline, loginMicrosoft, removeAccount, selectAccount, selectedAccount } from './accounts';
import {
  cosmeticModel,
  cosmeticsState,
  deleteSkin,
  equip,
  news,
  redeem,
  removeCustomCape,
  uploadCape,
  uploadSkin,
} from './cosmetics';
import { runDevTest } from './devtest';
import { gameState, getVersions, killGame, play, versionInfo } from './game';
import { setDiscordLauncherRunning, setDiscordPlayerName, stopDiscordRpc } from './discord';
import { panoramaImages } from './panorama';
import { serverList } from './servers';
import { checkForUpdates, installUpdate, startUpdater, updaterState } from './updater';
import { clearOfflineSkin, currentSkin, saveOfflineSkin, saveOfflineSkinPng } from './skin';
import { DATA_DIR, DEFAULT_API_URL, DEV_MODE, getSettings, saveSettings } from './store';

let win: BrowserWindow | null = null;

function startupLog(message: string): void {
  const line = `[${new Date().toISOString()}] ${message}\n`;
  try {
    const file = join(app.getPath('userData'), 'startup.log');
    void mkdir(app.getPath('userData'), { recursive: true }).then(() => appendFile(file, line)).catch(() => {});
  } catch {
    // logging must never stop the launcher
  }
}

function syncDiscordPlayer(): void {
  setDiscordPlayerName(selectedAccount()?.name ?? null);
}

function showWindow(): void {
  if (!win || win.isDestroyed()) return;
  if (win.isMinimized()) win.restore();
  win.show();
  win.focus();
}

function createWindow(): void {
  win = new BrowserWindow({
    width: 1180,
    height: 720,
    minWidth: 980,
    minHeight: 620,
    frame: false,
    show: false,
    backgroundColor: '#05080f',
    title: 'King Client',
    icon: join(
      __dirname,
      '..',
      'renderer',
      'assets',
      process.platform === 'win32' ? 'icon.ico' : 'icon.png',
    ),
    webPreferences: {
      preload: join(__dirname, '..', 'preload', 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  });
  win.once('ready-to-show', showWindow);
  win.on('closed', () => {
    win = null;
  });
  // Links (z. B. zu Modrinth) im normalen Browser öffnen, nicht im Launcher
  win.webContents.setWindowOpenHandler(({ url }) => {
    if (url.startsWith('https://')) void shell.openExternal(url);
    return { action: 'deny' };
  });
  win.webContents.on('did-fail-load', (_event, code, description) => {
    startupLog(`Renderer failed to load: ${code} ${description}`);
    showWindow();
  });
  if (DEV_MODE && process.env.KINGCLIENT_SCREENSHOTS) void runDevTest(win, process.env.KINGCLIENT_SCREENSHOTS);
  // Show the window even if the renderer paints slowly or a GPU/WebGL problem hides ready-to-show.
  win.webContents.once('did-finish-load', () => setTimeout(showWindow, 400));
  setTimeout(showWindow, 2500);
  void win.loadFile(join(__dirname, '..', 'renderer', 'index.html')).catch((e) => {
    startupLog(`loadFile failed: ${e instanceof Error ? e.stack ?? e.message : String(e)}`);
    showWindow();
  });
  // If the renderer hangs before the first paint, force the window visible
  // after a longer timeout so the user is not stuck behind a zero-size or
  // hidden window.
  setTimeout(showWindow, 6000);
  // After the full startup sequence, make sure the window is visible even if
  // the renderer never painted.
  setTimeout(() => {
    if (!win || win.isDestroyed()) return;
    if (!win.isVisible()) showWindow();
  }, 12000);
}

// Keep the window visible even when the renderer is stuck.
setTimeout(() => {
  if (!win || win.isDestroyed()) return;
  if (!win.isVisible()) showWindow();
}, 20000);

function mainWindow(): BrowserWindow {
  if (!win) throw new Error('Kein Fenster');
  return win;
}

/** ipcMain.handle mit verständlichen Fehlermeldungen (in der eingestellten Sprache) für die Oberfläche. */
function handle<A extends unknown[]>(channel: string, fn: (...args: A) => unknown): void {
  ipcMain.handle(channel, async (_event, ...args) => {
    try {
      return await fn(...(args as A));
    } catch (e) {
      if (e instanceof LocalizedError) throw new Error(translate(getSettings().language, e.key, e.params));
      throw new Error((e as Error).message);
    }
  });
}

const IMAGE_TYPES: Record<string, string> = {
  png: 'image/png',
  jpg: 'image/jpeg',
  jpeg: 'image/jpeg',
  webp: 'image/webp',
  gif: 'image/gif',
  bmp: 'image/bmp',
};

/** Bild für ein eigenes Cape auswählen; die Oberfläche bekommt es als data:-URL und baut daraus das Cape. */
async function pickImage(): Promise<string | null> {
  // automatischer Test: festes Bild statt Dateidialog
  const testFile = DEV_MODE ? process.env.KINGCLIENT_TEST_CAPE : undefined;
  const result = testFile
    ? { canceled: false, filePaths: [testFile] }
    : await dialog.showOpenDialog(mainWindow(), {
        properties: ['openFile'],
        filters: [{ name: translate(getSettings().language, 'cosmetics.images'), extensions: Object.keys(IMAGE_TYPES) }],
      });
  const file = result.filePaths[0];
  if (result.canceled || !file) return null;
  const type = IMAGE_TYPES[file.split('.').pop()?.toLowerCase() ?? ''] ?? null;
  if (!type) throw new LocalizedError('cosmetics.imageError');
  if ((await stat(file)).size > 15 * 1024 * 1024) throw new LocalizedError('cosmetics.imageTooBig');
  return `data:${type};base64,${(await readFile(file)).toString('base64')}`;
}

function registerIpc(): void {
  handle('app-info', () => ({ version: LAUNCHER_VERSION, dataDir: DATA_DIR, dev: DEV_MODE, defaultApiUrl: DEFAULT_API_URL }));
  handle('versions', () => getVersions());
  handle('settings:get', () => getSettings());
  handle('settings:save', (patch: Partial<Settings>) => saveSettings(patch));
  handle('system-memory', () => Math.floor(os.totalmem() / 1024 / 1024));

  handle('accounts', () => accountsState());
  handle('accounts:microsoft', async () => {
    const state = await loginMicrosoft(mainWindow());
    syncDiscordPlayer();
    return state;
  });
  handle('accounts:offline', (name: string, password: string) => {
    const state = addOffline(name, password);
    syncDiscordPlayer();
    return state;
  });
  handle('accounts:select', (id: string, password?: string) => {
    const state = selectAccount(id, password);
    syncDiscordPlayer();
    return state;
  });
  handle('accounts:remove', (id: string) => {
    const state = removeAccount(id);
    syncDiscordPlayer();
    return state;
  });
  handle('skin', () => currentSkin());
  handle('skin:pick', async () => {
    const result = await dialog.showOpenDialog(mainWindow(), {
      properties: ['openFile'],
      filters: [{ name: translate(getSettings().language, 'cosmetics.skinFiles'), extensions: ['png'] }],
    });
    const file = result.filePaths[0];
    if (result.canceled || !file) return null;
    return saveOfflineSkin(file);
  });
  handle('skin:clear', () => clearOfflineSkin());
  handle('skin:save-offline', (png: string) => {
    if (typeof png !== 'string' || png.length > 700 * 1024) throw new LocalizedError('error.invalidSkin');
    return saveOfflineSkinPng(Buffer.from(png.replace(/^data:image\/png;base64,/, ''), 'base64'));
  });
  handle('skin:pick-image', async () => {
    const result = await dialog.showOpenDialog(mainWindow(), {
      properties: ['openFile'],
      filters: [{ name: translate(getSettings().language, 'cosmetics.skinFiles'), extensions: ['png'] }],
    });
    const file = result.filePaths[0];
    if (result.canceled || !file) return null;
    if ((await stat(file)).size > 512 * 1024) throw new LocalizedError('error.invalidWardrobeSkin');
    const bytes = await readFile(file);
    if (!isWorkerSkinPng(bytes)) throw new LocalizedError('error.invalidWardrobeSkin');
    return `data:image/png;base64,${bytes.toString('base64')}`;
  });

  handle('play', (version: string, server?: string) => {
    saveSettings({ lastVersion: version });
    return play(version, mainWindow(), server ?? null);
  });
  handle('servers', () => serverList());
  handle('news', () => news());
  handle('panorama', () => panoramaImages());
  handle('game:state', () => gameState());
  handle('game:kill', () => killGame());

  handle('mods:search', async (params: SearchParams) => search(params, (await versionInfo(params.gameVersion)).loader));
  handle('mods:installed', async (version: string, type: ProjectType) =>
    openInstance(DATA_DIR, version, (await versionInfo(version)).loader).list(type),
  );
  handle('mods:install', async (version: string, projectId: string, type: ProjectType) =>
    openInstance(DATA_DIR, version, (await versionInfo(version)).loader).install(type, projectId),
  );
  handle('mods:remove', async (version: string, type: ProjectType, file: string) =>
    openInstance(DATA_DIR, version, (await versionInfo(version)).loader).remove(type, file),
  );
  handle('mods:toggle', async (version: string, type: ProjectType, file: string) =>
    openInstance(DATA_DIR, version, (await versionInfo(version)).loader).toggle(type, file),
  );
  handle('mods:shaders-supported', async (version: string) => shadersSupported(version, (await versionInfo(version)).loader));

  handle('cosmetics', () => cosmeticsState());
  handle('cosmetics:model', (id: string) => cosmeticModel(id));
  handle('cosmetics:equip', (slot: CosmeticSlot, id: string | null) => equip(slot, id));
  handle('cosmetics:redeem', (code: string) => redeem(code));
  handle('cosmetics:skin:upload', (png: string) => uploadSkin(png));
  handle('cosmetics:skin:delete', () => deleteSkin());
  handle('cosmetics:pick-image', () => pickImage());
  handle('cosmetics:upload-cape', (png: Uint8Array) => uploadCape(Buffer.from(png)));
  handle('cosmetics:remove-cape', () => removeCustomCape());

  handle('theme-art', async (file: unknown) => {
    const f = file as { path?: string; size: number };
    if (!f || !f.path || f.size > 2 * 1024 * 1024) throw new LocalizedError('settings.themeTooBig');
    return (await readFile(f.path)).toString('base64');
  });

  handle('updater:state', () => updaterState());
  handle('updater:check', () => checkForUpdates());
  handle('updater:install', () => installUpdate());
  handle('discord:invite', () => shell.openExternal('https://discord.gg/tBRmJmpAPB'));

  handle('open-folder', async (kind: 'data' | 'instance' | 'logs', version?: string) => {
    const dir =
      kind === 'data' ? DATA_DIR : kind === 'logs' ? join(instanceDir(DATA_DIR, version ?? ''), 'logs') : instanceDir(DATA_DIR, version ?? '');
    const error = await shell.openPath(dir);
    if (error) throw new LocalizedError('error.folderMissing');
  });

  ipcMain.on('window', (_event, action: 'minimize' | 'close') => {
    if (action === 'minimize') win?.minimize();
    else win?.close();
  });
}



app.setName('King Client');
app.setAppUserModelId('com.kingclient.launcher');
app.on('before-quit', stopDiscordRpc);
if (!app.requestSingleInstanceLock()) {
  app.quit();
} else {
  app.on('second-instance', () => {
    if (!win) createWindow();
    else showWindow();
  });
  process.on('uncaughtException', (error) => {
    startupLog(`Uncaught error: ${error.stack ?? error.message}`);
    if (win && !win.isDestroyed()) showWindow();
  });
  process.on('unhandledRejection', (reason) => {
    startupLog(`Unhandled rejection: ${reason instanceof Error ? reason.stack ?? reason.message : String(reason)}`);
  });
  void app
    .whenReady()
    .then(() => {
      startupLog('App ready');
      registerIpc();
      startUpdater();
      createWindow();
      setDiscordLauncherRunning(true, selectedAccount()?.name ?? null, startupLog);
    })
    .catch((error) => {
      startupLog(`Startup failed: ${error instanceof Error ? error.stack ?? error.message : String(error)}`);
      dialog.showErrorBox('King Client', error instanceof Error ? error.message : String(error));
      app.quit();
    });
  app.on('window-all-closed', () => app.quit());
}
