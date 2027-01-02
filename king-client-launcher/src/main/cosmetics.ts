// Connection to the King Client cosmetics Worker.
// Premium accounts use the Minecraft v2 challenge; offline accounts use /v1/auth/offline and a saved key.
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { LocalizedError, translate, type Lang } from '../shared/i18n';
import type { Cosmetic, CosmeticSlot, CosmeticsState, Equipment, NewsItem, Rarity } from '../shared/types';
import { fetchJson, HttpError, postJson } from '../core/http';
import { isWorkerSkinPng } from '../core/skinPng';
import { joinSession } from '../core/microsoft';
import {
  signInOfflineWorker,
  type OfflineWorkerResponse,
} from '../core/offlineWorkerAuth';
import { deriveServerId } from '../core/workerAuth';
import { selectedAccount, validMinecraftToken } from './accounts';
import {
  apiUrl as api,
  DATA_DIR,
  getAccountsFile,
  getSettings,
  offlineWorkerKey,
  saveAccountsFile,
  saveOfflineWorkerKey,
  type StoredAccount,
} from './store';

const t = (key: Parameters<typeof translate>[1], params?: Parameters<typeof translate>[2]) => translate(getSettings().language, key, params);
const SLOTS: CosmeticSlot[] = ['head', 'back', 'aura', 'emote'];

interface UnlockEntry {
  id: string;
  slot: string;
  name?: string;
  names?: Record<string, string>;
  unlocked?: boolean;
  unlocks_at?: string | null;
  hash?: string;
  locked?: boolean;
}

interface WorkerPart {
  name?: string;
  cubes?: { origin: [number, number, number]; size: [number, number, number]; uv: [number, number]; inflate?: number; mirror?: boolean }[];
  children?: WorkerPart[];
}

interface WorkerAnimation {
  part: string;
  motion?: string;
  axis?: 'x' | 'y' | 'z';
  amplitude?: number;
  period?: number;
  phase?: number;
}

interface WorkerItem {
  format?: number;
  id: string;
  slot: string;
  bone?: string;
  names?: Record<string, string>;
  parts?: WorkerPart[];
  animations?: WorkerAnimation[];
  texture?: { png?: string; width?: number; height?: number };
  animation?: {
    png?: string;
    frameWidth?: number;
    frameHeight?: number;
    frames?: number;
    frameMs?: number;
  };
  aura?: { at?: string; alpha?: number; glow?: boolean };
  emote?: {
    length: number;
    blend?: number;
    tracks: { part: string; keys: { t: number; rotation: [number, number, number]; ease?: string }[] }[];
  };
}

interface MeResponse {
  owned?: string[];
  equipped?: Record<string, unknown>;
  emotes?: string[];
  skin?: string | null;
}

interface ModelPart {
  name?: string;
  cubes?: { from: [number, number, number]; size: [number, number, number]; uv: [number, number]; inflate?: number; mirror?: boolean }[];
  animation?: { type: 'flap' | 'spin' | 'bob' | 'sway'; axis?: 'x' | 'y' | 'z'; amplitude?: number; speed?: number; phase?: number };
  children?: ModelPart[];
}

interface ModelJson {
  attach: 'head' | 'body' | 'feet';
  textureWidth: number;
  textureHeight: number;
  parts: ModelPart[];
  aura?: { alpha: number; glow: boolean };
  capeAnimation?: {
    textureUrl: string;
    frameWidth: number;
    frameHeight: number;
    frames: number;
    frameMs: number;
  };
  emote?: WorkerItem['emote'];
}

interface CachedItem {
  entry: UnlockEntry;
  /** null when /v1/items/<id> returned 404 or an unreadable answer: the card keeps a placeholder. */
  raw: WorkerItem | null;
  model: ModelJson | null;
  textureUrl: string;
  names: Partial<Record<Lang, string>>;
}

/** Worker sessions per account and Worker address, kept in memory until the launcher closes. */
const sessions = new Map<string, { token: string; expiresAt: number }>();
const itemCaches = new Map<string, Map<string, CachedItem>>();
const unlockCaches = new Map<string, Map<string, UnlockEntry>>();
const emoteSelections = new Map<string, string | null>();

function cacheFor(base: string): Map<string, CachedItem> {
  let cache = itemCaches.get(base);
  if (!cache) {
    cache = new Map();
    itemCaches.set(base, cache);
  }
  return cache;
}

function pngSize(bytes: Buffer): { width: number; height: number } {
  if (bytes.length >= 24 && bytes.readUInt32BE(12) === 0x49484452) {
    return { width: bytes.readUInt32BE(16), height: bytes.readUInt32BE(20) };
  }
  return { width: 64, height: 64 };
}

function convertNames(names: Record<string, string> | undefined, fallback?: string): Partial<Record<Lang, string>> {
  const out: Partial<Record<Lang, string>> = {};
  for (const [key, value] of Object.entries(names ?? {})) {
    const short = key.split(/[_-]/)[0].toLowerCase() as Lang;
    if (['en', 'de', 'fr', 'es', 'tr', 'ru'].includes(short) && !out[short]) out[short] = value;
  }
  if (!out.en && fallback) out.en = fallback;
  return out;
}

function motionType(motion: string | undefined): 'flap' | 'spin' | 'bob' | 'sway' {
  if (motion === 'spin') return 'spin';
  if (motion === 'bob') return 'bob';
  if (motion === 'sway') return 'sway';
  return 'flap';
}

function convertModel(item: WorkerItem, texture: { width: number; height: number }, attach: 'head' | 'body'): ModelJson {
  const animations = new Map<string, WorkerAnimation[]>();
  for (const a of item.animations ?? []) animations.set(a.part, [...(animations.get(a.part) ?? []), a]);
  const convertPart = (part: WorkerPart): ModelPart => {
    const anim = part.name ? animations.get(part.name)?.[0] : undefined;
    const out: ModelPart = {
      name: part.name,
      cubes: (part.cubes ?? []).map((cube) => ({
        // Head/body parts are bone-local. The player root is 24 pixels above the feet.
        from: [cube.origin[0], cube.origin[1] + (item.slot === 'aura' ? 24 : 0), cube.origin[2]],
        size: cube.size,
        uv: cube.uv,
        inflate: cube.inflate ?? 0,
        mirror: cube.mirror,
      })),
      children: (part.children ?? []).map(convertPart),
    };
    if (anim) {
      const period = anim.period && anim.period > 0 ? anim.period : 40;
      out.animation = {
        type: motionType(anim.motion),
        axis: anim.axis ?? 'y',
        amplitude: anim.amplitude ?? 0,
        speed: 20 / period,
        phase: anim.phase ?? 0,
      };
    }
    return out;
  };
  return {
    attach: item.slot === 'aura' ? 'feet' : attach,
    textureWidth: texture.width,
    textureHeight: texture.height,
    parts: (item.parts ?? []).map(convertPart),
    ...(item.aura
      ? { aura: { alpha: Math.max(0, Math.min(1, item.aura.alpha ?? 1)), glow: item.aura.glow === true } }
      : {}),
    ...(item.animation?.png
      ? {
          capeAnimation: {
            textureUrl: `data:image/png;base64,${item.animation.png.replace(/^data:image\/png;base64,/, '')}`,
            frameWidth: item.animation.frameWidth ?? 80,
            frameHeight: item.animation.frameHeight ?? 128,
            frames: Math.max(1, item.animation.frames ?? 1),
            frameMs: Math.max(1, item.animation.frameMs ?? 40),
          },
        }
      : {}),
    ...(item.emote ? { emote: item.emote } : {}),
  };
}

async function loadItem(base: string, entry: UnlockEntry): Promise<CachedItem> {
  const cache = cacheFor(base);
  const cached = cache.get(entry.id);
  if (cached) {
    cached.entry = entry;
    return cached;
  }

  const raw = await fetchJson<WorkerItem>(`${base}/v1/items/${encodeURIComponent(entry.id)}`);
  let textureUrl = '';
  let model: ModelJson | null = null;
  const names = convertNames(raw?.names ?? entry.names, entry.name);
  if (raw) {
    const png = (raw.texture?.png ?? '').replace(/^data:image\/png;base64,/, '');
    const bytes = Buffer.from(png, 'base64');
    const size = raw.texture?.width && raw.texture?.height ? { width: raw.texture.width, height: raw.texture.height } : pngSize(bytes);
    textureUrl = png ? `data:image/png;base64,${png}` : '';
    const attach = raw.bone === 'head' || entry.slot === 'head' ? 'head' : 'body';
    if ((entry.slot === 'emote' || textureUrl) && (raw.parts?.length || raw.emote)) model = convertModel(raw, size, attach);
  }
  const item: CachedItem = { entry, raw, model, textureUrl, names };
  cache.set(entry.id, item);
  return item;
}

async function fetchUnlocks(base: string): Promise<UnlockEntry[]> {
  const raw = await fetchJson<UnlockEntry[] | { items?: UnlockEntry[] }>(`${base}/unlocks`);
  const list = Array.isArray(raw) ? raw : raw?.items ?? [];
  return list.filter((e) => e && typeof e.id === 'string' && SLOTS.includes(e.slot as CosmeticSlot));
}

async function fetchCatalogue(base: string): Promise<UnlockEntry[]> {
  const response = await fetchJson<{ items?: UnlockEntry[] }>(`${base}/v1/catalogue`);
  return (response.items ?? []).filter((item) =>
    item && typeof item.id === 'string' && SLOTS.includes(item.slot as CosmeticSlot),
  );
}

function parseEquipped(value: unknown): Equipment {
  const equipped: Equipment = { head: null, back: null, aura: null, emote: null, cape: null, hat: null, face: null, wings: null, pet: null };
  if (!value || typeof value !== 'object') return equipped;
  for (const slot of SLOTS) {
    const id = (value as Record<string, unknown>)[slot];
    if (typeof id === 'string' && id) equipped[slot] = id;
  }
  return equipped;
}

function httpDetails(e: unknown): string {
  if (e instanceof HttpError) {
    try {
      const parsed = JSON.parse(e.body) as { error?: string; message?: string; detail?: string };
      return parsed.error ?? parsed.message ?? parsed.detail ?? (e.body.trim() || `HTTP ${e.status}`);
    } catch {
      return e.body.trim() || `HTTP ${e.status}`;
    }
  }
  return e instanceof Error ? e.message : String(e);
}

function failure(e: unknown): LocalizedError {
  if (e instanceof HttpError) return new LocalizedError('error.server', { details: httpDetails(e) });
  if (e instanceof LocalizedError) return e;
  return new LocalizedError('error.server', { details: httpDetails(e) });
}

/**
 * Session at the Worker.
 * Premium (Microsoft) accounts use the v2 challenge; the Minecraft token goes only to Mojang.
 * Offline accounts use POST /v1/auth/offline: first {name} (returns a key), then {name, key}.
 */
export async function cosmeticsSession(account: StoredAccount): Promise<string> {
  const base = api();
  const key = `${account.id}@${base}`;
  const cached = sessions.get(key);
  if (cached && cached.expiresAt - Date.now() > 60_000) return cached.token;

  let token: string;
  let expiresIn: number;
  if (account.type === 'offline') {
    const fresh = getAccountsFile().accounts.find((a) => a.id === account.id) ?? account;
    try {
      const auth = await signInOfflineWorker(
        fresh.name,
        fresh.offlineWorkerKey ?? offlineWorkerKey(fresh.name),
        (body) => postJson<OfflineWorkerResponse>(`${base}/v1/auth/offline`, body),
        (workerKey) => saveOfflineWorkerKey(account.id, workerKey),
      );
      token = auth.session;
      expiresIn = auth.expiresIn;
    } catch (e) {
      throw failure(e);
    }
  } else {
    const accessToken = await validMinecraftToken(account);
    const fresh = getAccountsFile().accounts.find((a) => a.id === account.id) ?? account;
    const start = await postJson<{ nonce?: string; v?: number; server_id?: string }>(`${base}/v1/auth/start`, {});
    let serverId: string | null = null;
    let finishBody: Record<string, unknown>;
    if (start.nonce && start.v === 2) {
      serverId = deriveServerId(start.nonce);
      if (!serverId) throw new LocalizedError('error.server', { details: 'invalid challenge' });
      finishBody = { nonce: start.nonce, name: fresh.name, v: 2 };
    } else if (start.server_id) {
      serverId = start.server_id;
      finishBody = { name: fresh.name, server_id: start.server_id, v: 1 };
    } else {
      throw new LocalizedError('error.server', { details: 'unsupported sign-in' });
    }
    // Only Mojang receives the Minecraft access token.
    await joinSession(accessToken, fresh.uuid, serverId);
    const finish = await postJson<{ session: string; expires_in?: number }>(`${base}/v1/auth/finish`, finishBody);
    token = finish.session;
    expiresIn = finish.expires_in ?? 3600;
  }
  const session = { token, expiresAt: Date.now() + expiresIn * 1000 };
  sessions.set(key, session);
  return token;
}

async function workerFetch<T>(method: string, path: string, body?: unknown, retry = true): Promise<T> {
  const account = selectedAccount();
  if (!account) throw new LocalizedError('cosmetics.loginRequired');
  const token = await cosmeticsSession(account);
  const url = `${api()}${path}`;
  try {
    return await fetchJson<T>(url, {
      method,
      headers: {
        Authorization: `Bearer ${token}`,
        ...(body !== undefined ? { 'Content-Type': 'application/json' } : {}),
      },
      ...(body !== undefined ? { body: JSON.stringify(body) } : {}),
    });
  } catch (e) {
    if (e instanceof HttpError && e.status === 401 && retry) {
      sessions.delete(`${account.id}@${api()}`);
      return workerFetch<T>(method, path, body, false);
    }
    throw e;
  }
}

export async function cosmeticsState(): Promise<CosmeticsState> {
  const base = api();
  const earlyCustomCape = selectedAccount()?.type === 'offline' && selectedAccount()?.offlineCapePng
    ? `data:image/png;base64,${selectedAccount()!.offlineCapePng}`
    : null;
  if (!base) return { online: false, catalog: [], equipped: parseEquipped(null), skin: null, customCape: earlyCustomCape, error: t('cosmetics.noServer'), owned: [] };

  let entries: UnlockEntry[];
  let unlocks: UnlockEntry[] = [];
  let stateError: string | null = null;
  try {
    [entries, unlocks] = await Promise.all([fetchCatalogue(base), fetchUnlocks(base)]);
  } catch (e) {
    const message = failure(e);
    return {
      online: false,
      catalog: [],
      equipped: parseEquipped(null),
      skin: null,
      customCape: earlyCustomCape,
      error: translate(getSettings().language, message.key, message.params),
      owned: [],
    };
  }
  const unlockById = new Map(unlocks.map((entry) => [entry.id, entry]));
  entries = entries.map((entry) => ({
    ...unlockById.get(entry.id),
    ...entry,
    unlocks_at: entry.unlocks_at ?? unlockById.get(entry.id)?.unlocks_at ?? null,
  }));
  unlockCaches.set(base, new Map(entries.map((e) => [e.id, e])));
  const loadedResults = await Promise.allSettled(entries.map((e) => loadItem(base, e)));
  const loaded = loadedResults.map((result, index) => {
    if (result.status === 'fulfilled') return result.value;
    stateError ??= translate(
      getSettings().language,
      failure(result.reason).key,
      failure(result.reason).params,
    );
    return {
      entry: entries[index],
      raw: null,
      model: null,
      textureUrl: '',
      names: convertNames(entries[index].names, entries[index].name),
    } satisfies CachedItem;
  });
  let owned: string[] = [];
  let equipped = parseEquipped(null);
  let skin: import('../shared/types').SkinInfo | null = null;
  let error: string | null = stateError;
  const selected = selectedAccount();
  const customCape = selected?.type === 'offline' && selected.offlineCapePng
    ? `data:image/png;base64,${selected.offlineCapePng}`
    : null;
  const account = selectedAccount();
  if (!account) {
    error = t('cosmetics.loginRequired');
  } else {
    try {
      const me = await workerFetch<MeResponse>('GET', '/v1/me');
      owned = Array.isArray(me.owned) ? me.owned.filter((x): x is string => typeof x === 'string') : [];
      equipped = parseEquipped(me.equipped);
      if (emoteSelections.has(account.id)) equipped.emote = emoteSelections.get(account.id) ?? null;
      if (typeof me.skin === 'string') {
        const path = me.skin;
        if (/^\/v1\/skin\/[0-9a-f-]+$/i.test(path)) {
          const response = await fetch(`${base}${path}`, { headers: { 'User-Agent': 'KingClient' } });
          if (!response.ok) throw new HttpError(response.status, `${base}${path}`, await response.text().catch(() => ''));
          const image = Buffer.from(await response.arrayBuffer());
          skin = { dataUrl: `data:image/png;base64,${image.toString('base64')}`, slim: false };
        }
      }
    } catch (e) {
      error =
        e instanceof HttpError
          ? t('error.server', { details: httpDetails(e) })
          : e instanceof LocalizedError
            ? translate(getSettings().language, e.key, e.params)
            : t('error.server', { details: httpDetails(e) });
    }
  }
  const ownedSet = new Set(owned);
  const catalog: Cosmetic[] = loaded.map((item) => {
    const owned = ownedSet.has(item.entry.id);
    const locked =
      item.entry.locked ??
      (typeof item.entry.unlocked === 'boolean' ? !item.entry.unlocked : !owned);
    return {
      id: item.entry.id,
      type: item.entry.slot as CosmeticSlot,
      rarity: 'common' as Rarity,
      names: item.names,
      textureUrl: item.textureUrl,
      modelUrl: item.model ? 'horizon' : null,
      thumbnailUrl: null,
      locked,
      unlocked: item.entry.unlocked ?? !locked,
      unlocksAt: item.entry.unlocks_at ?? null,
      owned,
    };
  });
  return { online: true, catalog, equipped, skin, customCape, error, owned };
}

/** 3D model of an item, converted from the Worker's Horizon format. */
export async function cosmeticModel(id: string): Promise<unknown> {
  if (!/^[a-z0-9_]+$/.test(id)) throw new Error('invalid id');
  const base = api();
  const cache = cacheFor(base);
  let item = cache.get(id);
  if (!item?.model) {
    await cosmeticsState();
    item = cache.get(id);
  }
  if (!item) {
    const entry: UnlockEntry = { id, slot: unlockCaches.get(base)?.get(id)?.slot ?? 'head' };
    item = await loadItem(base, entry);
  }
  if (!item.model) throw new Error('model not found');
  return item.model;
}

export async function equip(slot: CosmeticSlot, id: string | null): Promise<CosmeticsState> {
  if (!SLOTS.includes(slot)) throw new LocalizedError('error.server', { details: `unknown slot ${slot}` });
  if (slot === 'emote') {
    try {
      await workerFetch('POST', '/v1/emote', { emote: id });
    } catch (e) {
      throw failure(e);
    }
    const account = selectedAccount();
    if (account) emoteSelections.set(account.id, id);
    const state = await cosmeticsState();
    state.equipped.emote = id;
    return state;
  }
  try {
    await workerFetch('POST', '/v1/equipped', { slot, item: id });
  } catch (e) {
    throw failure(e);
  }
  return cosmeticsState();
}

/** Redeems a code for the signed-in (premium or offline) account. */
export async function redeem(code: string): Promise<CosmeticsState> {
  const trimmed = code.trim();
  if (!trimmed) throw new LocalizedError('error.invalidCode');
  const account = selectedAccount();
  if (!account) throw new LocalizedError('cosmetics.loginRequired');
  try {
    await workerFetch('POST', '/redeem', { code: trimmed });
  } catch (e) {
    throw failure(e);
  }
  return cosmeticsState();
}

/** Uploads a checked skin PNG to the selected Worker account. */
export async function uploadSkin(png: string): Promise<CosmeticsState> {
  const encoded = png.replace(/^data:image\/png;base64,/, '');
  const bytes = Buffer.from(encoded, 'base64');
  if (bytes.toString('base64') !== encoded || !isWorkerSkinPng(bytes)) {
    throw new LocalizedError('error.invalidWardrobeSkin');
  }
  try {
    await workerFetch('POST', '/v1/skin', { png: encoded });
  } catch (e) {
    throw failure(e);
  }
  return cosmeticsState();
}

export async function deleteSkin(): Promise<CosmeticsState> {
  try {
    await workerFetch('DELETE', '/v1/skin');
  } catch (e) {
    throw failure(e);
  }
  return cosmeticsState();
}

/** Items other players wear: POST /v1/worn {"players"}. */
export async function worn(players: string[]): Promise<unknown> {
  return postJson(`${api()}/v1/worn`, { players });
}

/** Saves a custom cape for the selected (offline) account; online accounts have no Worker upload yet. */
export async function uploadCape(png: Buffer): Promise<CosmeticsState> {
  const account = selectedAccount();
  if (account?.type === 'offline') {
    saveAccountsFile((file) => {
      const target = file.accounts.find((a) => a.id === account.id);
      if (target) target.offlineCapePng = png.toString('base64');
    });
  }
  return cosmeticsState();
}

export async function removeCustomCape(): Promise<CosmeticsState> {
  const account = selectedAccount();
  if (account?.type === 'offline') {
    saveAccountsFile((file) => {
      const target = file.accounts.find((a) => a.id === account.id);
      if (target) delete target.offlineCapePng;
    });
  }
  return cosmeticsState();
}

/**
 * Writes the offline account's equipped Worker items as item JSON files for HORIZON_COSMETICS_LOCAL.
 * The game's local mode reads this folder without a game login; cosmetics come from the Worker.
 */
export async function offlineCosmeticsDir(account: StoredAccount): Promise<string> {
  const base = api();
  let equipped = parseEquipped(account.offlineEquipped);
  let owned: string[] = [];
  try {
    const me = await workerFetch<MeResponse>('GET', '/v1/me');
    equipped = parseEquipped(me.equipped);
    owned = Array.isArray(me.owned) ? me.owned.filter((x): x is string => typeof x === 'string') : [];
  } catch {
    // Keep the game startable with the last locally saved choice when the Worker is unreachable.
  }
  const cache = cacheFor(base);
  let entries = unlockCaches.get(base);
  if (!entries?.size) {
    try {
      const list = await fetchUnlocks(base);
      entries = new Map(list.map((e) => [e.id, e]));
      unlockCaches.set(base, entries);
    } catch {
      entries = new Map();
    }
  }
  const ids = new Set<string>();
  for (const slot of SLOTS) {
    const id = equipped[slot];
    if (id) ids.add(id);
  }
  for (const id of owned) {
    if (entries.get(id)?.slot === 'emote') ids.add(id);
  }
  const rawById = new Map<string, WorkerItem>();
  for (const id of ids) {
    let item = cache.get(id);
    if (!item) item = await loadItem(base, entries.get(id) ?? { id, slot: 'head' });
    if (item.raw) rawById.set(id, item.raw);
  }
  const dir = join(DATA_DIR, 'horizon', 'offline-cosmetics', account.id);
  await rm(dir, { recursive: true, force: true });
  await mkdir(dir, { recursive: true });
  for (const [id, raw] of rawById) {
    await writeFile(join(dir, `${id}.json`), JSON.stringify(raw));
  }
  return dir;
}

/** News items shipped with the launcher (the Worker does not serve news). */
export async function news(): Promise<NewsItem[]> {
  try {
    return JSON.parse(await readFile(join(__dirname, '..', 'renderer', 'assets', 'news', 'news.json'), 'utf8')) as NewsItem[];
  } catch {
    return [];
  }
}
