import { randomUUID } from 'node:crypto';
import { createConnection, type Socket } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { buildDiscordActivity } from './discordActivity';
import { discordApplicationId } from './discordConfig';
import { getSettings } from './store';

const IMAGE_KEY = process.env.KINGCLIENT_DISCORD_IMAGE_KEY ?? 'kingclient';
const RETRY_MS = 15_000;
const CONNECT_TIMEOUT_MS = 1_000;
const MAX_FRAME_BYTES = 1_048_576;

let socket: Socket | null = null;
let ready = false;
let gameRunning = false;
let launcherRunning = false;
let playerName: string | null = null;
let connecting = false;
let retryTimer: NodeJS.Timeout | null = null;
let gameStartedAt = 0;
let warnedUnavailable = false;
let warnedMissingAppId = false;
let log: (message: string) => void = () => {};

function appId(): string | null {
  const settings = getSettings();
  const fromSettings = settings.discordAppId?.trim();
  if (fromSettings?.length ?? false) return fromSettings;
  return discordApplicationId();
}

function socketPaths(): string[] {
  if (process.platform === 'win32') {
    return Array.from({ length: 10 }, (_, index) => `\\\\?\\pipe\\discord-ipc-${index}`);
  }
  const directories = [
    process.env.XDG_RUNTIME_DIR,
    process.env.TMPDIR,
    process.env.TMP,
    process.env.TEMP,
    tmpdir(),
    '/tmp',
  ].filter((directory): directory is string => !!directory);
  return [...new Set(directories)].map((directory) => join(directory, 'discord-ipc-0'));
}

function writePayloadFrame(target: Socket, opcode: number, data: Buffer): void {
  const header = Buffer.alloc(8);
  header.writeUInt32LE(opcode, 0);
  header.writeUInt32LE(data.length, 4);
  target.write(Buffer.concat([header, data]));
}

function writeFrame(target: Socket, opcode: number, payload: unknown): void {
  writePayloadFrame(target, opcode, Buffer.from(JSON.stringify(payload)));
}

function setActivity(): void {
  if (!socket || !ready) return;
  const settings = getSettings();
  writeFrame(socket, 1, {
    cmd: 'SET_ACTIVITY',
    args: {
      pid: process.pid,
      activity: launcherRunning || gameRunning
        ? buildDiscordActivity(gameRunning, playerName, gameStartedAt, settings.language, IMAGE_KEY)
        : null,
    },
    nonce: randomUUID(),
  });
}

function handleFrame(target: Socket, opcode: number, data: Buffer): void {
  if (opcode === 2) {
    target.destroy();
    return;
  }
  if (opcode === 3) {
    writePayloadFrame(target, 4, data);
    return;
  }
  if (opcode !== 1) return;
  let message: { evt?: string; data?: { message?: string } };
  try {
    message = JSON.parse(data.toString('utf8')) as {
      evt?: string;
      data?: { message?: string };
    };
  } catch (error) {
    log(`Discord RPC returned invalid JSON: ${error instanceof Error ? error.message : String(error)}`);
    target.destroy();
    return;
  }
  if (message.evt === 'READY') {
    ready = true;
    setActivity();
  } else if (message.evt === 'ERROR') {
    log(`Discord RPC rejected the activity: ${message.data?.message ?? 'unknown error'}`);
  }
}

function attach(target: Socket): void {
  let buffer = Buffer.alloc(0);
  target.on('data', (chunk: Buffer) => {
    buffer = Buffer.concat([buffer, chunk]);
    while (buffer.length >= 8) {
      const opcode = buffer.readUInt32LE(0);
      const length = buffer.readUInt32LE(4);
      if (length > MAX_FRAME_BYTES) {
        log(`Discord RPC frame exceeded ${MAX_FRAME_BYTES} bytes.`);
        target.destroy();
        return;
      }
      if (buffer.length < length + 8) return;
      const data = buffer.subarray(8, length + 8);
      buffer = buffer.subarray(length + 8);
      handleFrame(target, opcode, data);
    }
  });
  target.on('error', (error) => {
    if (socket === target) log(`Discord RPC connection failed: ${error.message}`);
  });
  target.on('close', () => {
    if (socket !== target) return;
    socket = null;
    ready = false;
    if (launcherRunning || gameRunning) scheduleRetry();
  });
  writeFrame(target, 0, { v: 1, client_id: appId() });
}

function connectSocket(path: string): Promise<Socket | null> {
  return new Promise((resolve) => {
    const target = createConnection(path);
    let settled = false;
    const finish = (result: Socket | null) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      resolve(result);
    };
    const timer = setTimeout(() => {
      target.destroy();
      finish(null);
    }, CONNECT_TIMEOUT_MS);
    target.once('connect', () => finish(target));
    target.once('error', () => finish(null));
    target.once('close', () => finish(null));
  });
}

function scheduleRetry(): void {
  if ((!launcherRunning && !gameRunning) || retryTimer) return;
  retryTimer = setTimeout(() => {
    retryTimer = null;
    void connect();
  }, RETRY_MS);
}

async function connect(): Promise<void> {
  if ((!launcherRunning && !gameRunning) || connecting || socket) return;
  if (!appId()) {
    if (!warnedMissingAppId) {
      log('Discord Rich Presence is disabled until KINGCLIENT_DISCORD_APP_ID is set or discordAppId is configured in launcher settings.');
      warnedMissingAppId = true;
    }
    return;
  }
  connecting = true;
  try {
    for (const path of socketPaths()) {
      const target = await connectSocket(path);
      if (!target) continue;
      if (!launcherRunning && !gameRunning) {
        target.destroy();
        return;
      }
      socket = target;
      target.setNoDelay(true);
      attach(target);
      warnedUnavailable = false;
      return;
    }
    if (!warnedUnavailable) {
      log('Discord is not running; Rich Presence will retry while King Client is open.');
      warnedUnavailable = true;
    }
    scheduleRetry();
  } finally {
    connecting = false;
  }
}

export function setDiscordLauncherRunning(
  running: boolean,
  name: string | null,
  writeLog: (message: string) => void,
): void {
  log = writeLog;
  launcherRunning = running;
  playerName = name;
  if (running) {
    void connect();
  } else if (!gameRunning) {
    stopDiscordRpc();
    return;
  }
  setActivity();
}

export function setDiscordPlayerName(name: string | null): void {
  playerName = name;
  setActivity();
}

export function setDiscordGameRunning(running: boolean, writeLog: (message: string) => void): void {
  log = writeLog;
  if (running === gameRunning) return;
  gameRunning = running;
  if (running) {
    gameStartedAt = Math.floor(Date.now() / 1000);
    void connect();
  }
  setActivity();
}

export function stopDiscordRpc(): void {
  launcherRunning = false;
  gameRunning = false;
  if (retryTimer) clearTimeout(retryTimer);
  retryTimer = null;
  setActivity();
  socket?.end();
  socket = null;
  ready = false;
}
