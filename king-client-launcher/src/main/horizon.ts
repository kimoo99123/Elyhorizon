// Downloads, prepares and starts the native 26.3 Rust King Client with cosmetics enabled.
import { app } from 'electron';
import AdmZip from 'adm-zip';
import type { ChildProcess } from 'node:child_process';
import { spawn, spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { copyFile, mkdir, readFile, rm, stat, writeFile } from 'node:fs/promises';
import { freemem, homedir, totalmem } from 'node:os';
import { dirname, join } from 'node:path';
import { createInterface } from 'node:readline';
import { LocalizedError, translate } from '../shared/i18n';
import type { Progress, ProgressOrStatus } from '../shared/types';
import { serializeSession, type MicrosoftLaunchAccount } from '../core/launch';
import { installVersion } from '../core/install';
import { downloadFile } from '../core/http';
import { apiUrl, DATA_DIR, getSettings } from './store';

const VERSION = '26.3';
/**
 * The native client package bundled with the installer or published beside it (`v<launcher version>`).
 * It must be a Windows build of this checkout; a copy built anywhere else
 * ran only under an emulator and died on players' PCs with 0xC0000005 before printing a word.
 * `HORIZON_PACKAGE_URL` overrides it.
 */
function packageUrl(): string {
  const version = app.getVersion();
  return process.env.HORIZON_PACKAGE_URL
    ?? `https://github.com/kiadkiad676767-lgtm/KingClient/releases/download/kng-client-v${version}/King-Client-Windows-x64-portable-${version}.zip`;
}

const PACKAGE_ZIP = join(DATA_DIR, 'horizon', 'native.zip');
const NATIVE_DIR = join(DATA_DIR, 'horizon', 'native');
/** The package version NATIVE_DIR holds; another version there is replaced, not reused. */
const PACKAGE_MARKER = join(NATIVE_DIR, 'package-version');
const RESOURCES_DIR = join(DATA_DIR, 'horizon', 'resources');
const MINECRAFT_DIR = join(DATA_DIR, 'horizon', 'minecraft');
const GAME_DIR = join(DATA_DIR, 'horizon', 'game');

interface KngConfig {
  installed_client?: string;
  prepared_resources_directory?: string;
  game_directory?: string;
}

function exeName(): string {
  return process.platform === 'win32' ? 'horizon-client.exe' : 'horizon-client';
}

function preparerName(): string {
  return process.platform === 'win32' ? 'horizon-prepare.exe' : 'horizon-prepare';
}

async function isFile(path: string): Promise<boolean> {
  try {
    return (await stat(path)).isFile();
  } catch {
    return false;
  }
}

async function readKngConfig(): Promise<KngConfig> {
  const data = app.getPath('appData');
  const home = homedir();
  const candidates = [
    join(data, 'KingClient', 'KingClient', 'launcher.json'),
    join(data, 'KingClient', 'KingClient', 'config', 'launcher.json'),
    join(data, 'KingClient', 'launcher.json'),
    join(data, 'kingclient', 'launcher.json'),
    join(home, '.config', 'kingclient', 'launcher.json'),
    join(home, '.config', 'KingClient', 'KingClient', 'launcher.json'),
  ];
  for (const file of candidates) {
    try {
      return JSON.parse(await readFile(file, 'utf8')) as KngConfig;
    } catch {
      // next location
    }
  }
  return {};
}

async function nativeExecutable(): Promise<{ exe: string; root: string } | null> {
  const direct = process.env.HORIZON_CLIENT;
  if (direct && (await isFile(direct))) return { exe: direct, root: dirname(direct) };
  const roots = [process.env.HORIZON_NATIVE_DIR, NATIVE_DIR, join(process.resourcesPath, 'horizon')];
  for (const root of roots) {
    if (!root) continue;
    // The folder this launcher unpacks into holds one package version: a client left by an
    // earlier launcher (a build for another machine) is replaced, not run.
    if (root === NATIVE_DIR && !(await packageIsCurrent())) continue;
    const exe = join(root, exeName());
    if (await isFile(exe)) return { exe, root };
  }
  return null;
}

/** Whether the unpacked native package is this launcher's own. */
async function packageIsCurrent(): Promise<boolean> {
  try {
    return (await readFile(PACKAGE_MARKER, 'utf8')).trim() === app.getVersion();
  } catch {
    return false;
  }
}

/** Manifest schema written by this release's horizon-prepare (crates/horizon-prepare/src/lib.rs). */
const RESOURCE_SCHEMA = 7;

async function validResources(dir: string): Promise<boolean> {
  try {
    const manifest = JSON.parse(await readFile(join(dir, 'horizon-resources.json'), 'utf8')) as { minecraft?: string; schema?: number };
    return manifest.minecraft === VERSION && manifest.schema === RESOURCE_SCHEMA;
  } catch {
    return false;
  }
}

/**
 * Why a preparer that produced no output is gone: Windows ends a native program with an NTSTATUS
 * code (exit -1073741819, that is 0xC0000005), and the code says which kind of damage it is.
 */
function exitReason(code: number | null): string {
  if (code === null) return 'it did not report an exit code';
  const known: Record<number, string> = {
    0xc0000005: 'Windows ended the resource preparer with an access violation (0xC0000005): that binary is damaged or was built for another machine, not for this PC',
    0xc000001d: 'Windows ended the resource preparer with an illegal instruction (0xC000001D): that binary was built for a newer CPU than this one',
    0xc000007b: 'the resource preparer is not a valid 64-bit Windows program (0xC000007B)',
    0xc0000135: 'the resource preparer needs a DLL this PC does not have (0xC0000135)',
    0xc0000139: 'a DLL the resource preparer needs has no matching entry point (0xC0000139)',
    0xc0000142: 'Windows could not initialise the resource preparer (0xC0000142)',
  };
  return known[code >>> 0] ?? `the resource preparer stopped with exit code ${code} (0x${(code >>> 0).toString(16).toUpperCase()})`;
}

/**
 * Whether this preparer runs on this PC at all, asked before a preparation that would otherwise
 * die minutes in: `--version` opens no file and starts no Java.
 */
function preparerStarts(preparer: string): { ok: true } | { ok: false; reason: string } {
  const checked = spawnSync(preparer, ['--version'], { encoding: 'utf8', timeout: 30_000, windowsHide: true });
  if (checked.error) {
    const code = (checked.error as NodeJS.ErrnoException).code;
    return { ok: false, reason: code === 'ETIMEDOUT' ? 'it did not answer within 30 s' : `it could not be started (${checked.error.message})` };
  }
  if (checked.status !== 0) return { ok: false, reason: exitReason(checked.status) };
  if (!`${checked.stdout ?? ''}`.includes('horizon-prepare')) {
    return { ok: false, reason: 'it is not a horizon-prepare program' };
  }
  return { ok: true };
}

/**
 * The preparer to run: the one this launcher ships, else the one beside the native client, each
 * checked that it starts here. A binary built elsewhere (a Linux cross build, a stale copy) dies
 * on a player's PC with an access violation and no output, which is what this check reports.
 */
async function choosePreparer(native: { exe: string; root: string }, log: (line: string) => void): Promise<string> {
  const candidates = [
    process.env.HORIZON_PREPARE,
    join(process.resourcesPath, 'resources', preparerName()),
    join(process.resourcesPath, preparerName()),
    join(native.root, preparerName()),
  ].filter((p): p is string => Boolean(p));
  const refused: string[] = [];
  for (const candidate of candidates) {
    if (!(await isFile(candidate))) continue;
    const checked = preparerStarts(candidate);
    if (checked.ok) {
      log(`[kingclient] Resource preparer: ${candidate}`);
      return candidate;
    }
    log(`[kingclient] Skipping resource preparer ${candidate}: ${checked.reason}`);
    refused.push(`${candidate}: ${checked.reason}`);
  }
  throw new LocalizedError('error.server', {
    details: refused.length
      ? `No resource preparer starts on this PC. ${refused.join('. ')}. Reinstall King Client: the installer's resource preparer does not run here.`
      : `Missing resource preparer: no horizon-prepare was found in ${candidates.join(', ')}.`,
  });
}

async function ensureNativePackage(
  log: (line: string) => void,
  progress: (p: ProgressOrStatus) => void,
): Promise<{ exe: string; root: string }> {
  const existing = await nativeExecutable();
  if (existing) return existing;
  if (process.platform !== 'win32') {
    throw new LocalizedError('error.server', { details: 'Native client not found. Set HORIZON_NATIVE_DIR or install the King Client package.' });
  }
  progress({ kind: 'status', text: translate(getSettings().language, 'stage.native') });
  await mkdir(dirname(PACKAGE_ZIP), { recursive: true });
  const bundledPackage = join(process.resourcesPath, 'resources', 'horizon-package.zip');
  if (await isFile(bundledPackage)) {
    log('[kingclient] Using the bundled native 26.3 client…');
    await copyFile(bundledPackage, PACKAGE_ZIP);
  } else {
    log('[kingclient] Downloading the native 26.3 client…');
    await downloadFile({
      url: packageUrl(),
      path: PACKAGE_ZIP,
      onProgress: (received, total) => {
        if (total > 0) {
          progress({ stage: 'stage.native', done: Math.min(received / total, 1), total: 1 });
          return;
        }
        const receivedMb = (received / 1024 / 1024).toFixed(1);
        progress({
          kind: 'status',
          text: translate(getSettings().language, 'stage.nativeDownloadUnknown', { received: receivedMb }),
        });
      },
    });
  }
  progress({ stage: 'stage.native', done: 1, total: 1 });
  log('[kingclient] Extracting the native client…');
  progress({ stage: 'stage.nativeExtract', done: 0, total: 1 });
  // An older package (another launcher version, another build) is replaced whole.
  await rm(NATIVE_DIR, { force: true, recursive: true }).catch(() => {});
  await mkdir(NATIVE_DIR, { recursive: true });
  const zip = new AdmZip(PACKAGE_ZIP);
  const entries = zip.getEntries();
  for (const [index, entry] of entries.entries()) {
    const name = entry.entryName.replace(/\\/g, '/');
    const prefix = 'King-Client/';
    if (!name.startsWith(prefix)) continue;
    const rel = name.slice(prefix.length);
    if (!rel || rel.startsWith('/') || rel.includes('..')) continue;
    const target = join(NATIVE_DIR, rel);
    if (entry.isDirectory) {
      await mkdir(target, { recursive: true });
    } else {
      await mkdir(dirname(target), { recursive: true });
      await rm(target, { force: true });
      await zip.extractEntryTo(entry, dirname(target), false, true);
      const extracted = await stat(target).catch(() => null);
      if (!extracted || extracted.size !== entry.header.size) {
        throw new LocalizedError('error.server', {
          details: `Corrupt client package: ${rel} extracted ${extracted?.size ?? 0} of ${entry.header.size} bytes. Delete the horizon folder and try again.`,
        });
      }
    }
    progress({ stage: 'stage.nativeExtract', done: (index + 1) / entries.length, total: 1 });
  }
  progress({ stage: 'stage.nativeExtract', done: 1, total: 1 });
  await rm(PACKAGE_ZIP, { force: true });
  await writeFile(PACKAGE_MARKER, `${app.getVersion()}\n`).catch(() => {});
  const found = await nativeExecutable();
  if (!found) throw new LocalizedError('error.server', { details: 'The native client package had no horizon-client executable.' });
  return found;
}

async function prepareResources(native: { exe: string; root: string }, log: (line: string) => void, progress: (p: Progress) => void): Promise<string> {
  const config = await readKngConfig();
  const candidates = [process.env.HORIZON_RESOURCES, config.prepared_resources_directory, RESOURCES_DIR].filter((p): p is string => Boolean(p));
  for (const dir of candidates) {
    if (await validResources(dir)) return dir;
  }
  // A folder of half-written files from a preparation that stopped is not reusable: the preparer
  // writes what it has and reports the gap, so start it from an empty output once.
  log('[kingclient] Cleaning incomplete game resources…');
  await rm(RESOURCES_DIR, { force: true, recursive: true }).catch(() => {});

  const preparer = await choosePreparer(native, log);

  progress({ stage: 'stage.version', done: 0, total: 1 });
  await mkdir(MINECRAFT_DIR, { recursive: true });
  const lock = join(native.root, 'research-lock.json');
  if (await isFile(lock)) await copyFile(lock, join(MINECRAFT_DIR, 'research-lock.json'));
  await installVersion(MINECRAFT_DIR, VERSION, null, progress);

  progress({ stage: 'stage.prepare', done: 0, total: 1 });
  const output = RESOURCES_DIR;
  await mkdir(output, { recursive: true });
  const javaHome = join(native.root, 'runtime');
  const javaExe = join(javaHome, 'bin', process.platform === 'win32' ? 'java.exe' : 'java');
  const javacExe = join(javaHome, 'bin', process.platform === 'win32' ? 'javac.exe' : 'javac');
  const args = [
    '--prepare',
    '--complete',
    '--client-as-server',
    '--minecraft-dir',
    MINECRAFT_DIR,
    '--root',
    native.root,
    '--output',
    output,
    '--progress',
    'json',
  ];
  if (existsSync(javaHome)) args.push('--java-home', javaHome);
  const prepareLog = join(DATA_DIR, 'horizon', 'prepare.log');
  const lines: string[] = [];
  const note = (line: string) => {
    lines.push(line);
    if (lines.length > 120) lines.shift();
  };
  note(`[kingclient] ${new Date().toISOString()} prepare: ${preparer} ${args.join(' ')}`);
  note(`[kingclient] memory free/total: ${Math.round(freemem() / 1048576)} / ${Math.round(totalmem() / 1048576)} MB`);
  if (!(await isFile(javaExe)) || !(await isFile(javacExe))) {
    const detail = `The bundled Java 25 runtime is incomplete in ${javaHome} (${await isFile(javaExe) ? 'java.exe present' : 'java.exe missing'}, ${await isFile(javacExe) ? 'javac.exe present' : 'javac.exe missing'}). Delete the horizon folder and try again.`;
    await writeFile(prepareLog, [...lines, detail].join('\n')).catch(() => {});
    throw new LocalizedError('error.server', { details: detail });
  }
  const javaCheck = spawnSync(javaExe, ['-version'], { cwd: native.root, encoding: 'utf8', env: { ...process.env, JAVA_HOME: javaHome } });
  note(`[java] status ${javaCheck.status ?? 'null'} ${javaCheck.error ? javaCheck.error.message : ''}`);
  note((javaCheck.stderr || javaCheck.stdout || '').trim());
  if (javaCheck.error || (javaCheck.status !== 0 && javaCheck.status !== null)) {
    const reason = javaCheck.error?.message || (javaCheck.stderr || javaCheck.stdout || '').trim() || `exit ${javaCheck.status}`;
    const detail = `The bundled Java runtime does not start: ${reason}. Delete the horizon folder and try again.`;
    await writeFile(prepareLog, [...lines, detail].join('\n')).catch(() => {});
    throw new LocalizedError('error.server', { details: detail });
  }
  log(`[kingclient] Preparing 26.3 resources from ${MINECRAFT_DIR}…`);
  const child = spawn(preparer, args, {
    cwd: native.root,
    env: { ...process.env, JAVA_HOME: javaHome, HORIZON_PREPARE_JOBS: '1', HORIZON_PREPARE_ISOLATED: '1', RUST_BACKTRACE: 'full' },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  const preparerErrors: string[] = [];
  if (child.stdout) {
    createInterface({ input: child.stdout }).on('line', (line) => {
      note(`[stdout] ${line}`);
      try {
        const parsed = JSON.parse(line) as { message?: string; fraction?: number; error?: string };
        if (parsed.error) {
          preparerErrors.push(parsed.error);
          log(`[prepare] ${parsed.error}`);
        } else if (parsed.message) log(`[prepare] ${parsed.message}`);
        else if (typeof parsed.fraction === 'number') log(`[prepare] ${Math.round(parsed.fraction * 100)}%`);
      } catch {
        if (line.trim()) log(`[prepare] ${line}`);
      }
    });
  }
  if (child.stderr) {
    createInterface({ input: child.stderr }).on('line', (line) => {
      note(`[stderr] ${line}`);
      if (line.trim()) log(`[prepare] ${line}`);
    });
  }
  const code = await new Promise<number | null>((resolve) => child.on('exit', resolve));
  if (code !== 0 || !(await validResources(output))) {
    const hex = code === null ? 'null' : `0x${(code >>> 0).toString(16).toUpperCase()}`;
    const tail = preparerErrors.length ? preparerErrors.join(' | ') : lines.slice(-12).join('\n');
    const details = `Resource preparation failed (exit ${code ?? 'null'} ${hex}): ${exitReason(code)}. Preparer: ${preparer}; Java: ${javaExe}; output: ${output}. Log saved to ${prepareLog}. Last output:\n${tail}`;
    await writeFile(prepareLog, [...lines, details].join('\n')).catch(() => {});
    log('[prepare] ' + details);
    throw new LocalizedError('error.server', { details });
  }
  await writeFile(prepareLog, [...lines, `[kingclient] prepare OK (${code})`].join('\n')).catch(() => {});
  progress({ stage: 'stage.prepare', done: 1, total: 1 });
  return output;
}

export interface OfflineLaunchOptions {
  cosmeticsDir: string;
  skinPath: string | null;
  skinSlim: boolean;
  capePath: string | null;
}

export async function launchHorizon(
  playerName: string,
  server: string | null,
  log: (line: string) => void,
  progress: (p: Progress) => void,
  onLine: (line: string) => void,
  offline: OfflineLaunchOptions | null = null,
  onProgress?: (p: ProgressOrStatus) => void,
  session: MicrosoftLaunchAccount | null = null,
): Promise<ChildProcess> {
  const report: (p: ProgressOrStatus) => void = (p) => {
    if ('kind' in p) onProgress?.(p);
    else progress(p);
  };
  const native = await ensureNativePackage(log, report);
  if (onProgress) onProgress({ kind: 'status', text: 'Reading the game files…' });
  const resources = await prepareResources(native, log, progress);
  progress({ stage: 'stage.starting', done: 1, total: 1 });
  if (onProgress) onProgress({ kind: 'status', text: 'Launching Minecraft…' });
  await mkdir(GAME_DIR, { recursive: true });
  const args = ['--game-dir', GAME_DIR, '--resources', resources, '--name', playerName];
  if (server) args.push('--server', server);
  if (session) args.push('--session-stdin');
  const env: NodeJS.ProcessEnv = { ...process.env, HORIZON_COSMETICS: '1' };
  env.HORIZON_NO_DISCORD = '1';
  delete env.HORIZON_COSMETICS_LOCAL;
  delete env.HORIZON_COSMETICS_API;
  delete env.HORIZON_OFFLINE_SKIN;
  delete env.HORIZON_OFFLINE_SKIN_MODEL;
  delete env.HORIZON_OFFLINE_CAPE;
  if (offline) {
    env.HORIZON_COSMETICS_LOCAL = offline.cosmeticsDir;
    if (offline.skinPath) {
      env.HORIZON_OFFLINE_SKIN = offline.skinPath;
      env.HORIZON_OFFLINE_SKIN_MODEL = offline.skinSlim ? 'slim' : 'classic';
    }
    if (offline.capePath) {
      env.HORIZON_OFFLINE_CAPE = offline.capePath;
    }
    log(`[kingclient] Starting ${native.exe} (26.3 Rust) with offline cosmetics ${offline.cosmeticsDir}`);
  } else {
    env.HORIZON_COSMETICS_API = apiUrl();
    log(`[kingclient] Starting ${native.exe} (26.3 Rust) with cosmetics API ${apiUrl()}`);
  }
  const child = spawn(native.exe, args, {
    cwd: GAME_DIR,
    env,
    stdio: [session ? 'pipe' : 'ignore', 'pipe', 'pipe'],
  });
  if (session) {
    const stdin = child.stdin;
    if (!stdin) {
      child.kill();
      throw new Error('Could not open the native client session handoff.');
    }
    stdin.end(serializeSession(session));
  }
  for (const stream of [child.stdout, child.stderr]) {
    if (stream) createInterface({ input: stream }).on('line', onLine);
  }
  return child;
}
