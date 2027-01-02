// Skin des angemeldeten Spielers für die 3D-Vorschau im Launcher und das Spiel.
import AdmZip from 'adm-zip';
import { readdirSync } from 'node:fs';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { LocalizedError } from '../shared/i18n';
import type { SkinInfo } from '../shared/types';
import { fetchJson, USER_AGENT } from '../core/http';
import { isSkinPng } from '../core/skinPng';
import { selectedAccount } from './accounts';
import { DATA_DIR, getAccountsFile, saveAccountsFile, type StoredAccount } from './store';

const cache = new Map<string, SkinInfo>();

async function mojangSkin(uuid: string): Promise<SkinInfo | null> {
  const profile = await fetchJson<{ properties: { name: string; value: string }[] }>(
    `https://sessionserver.mojang.com/session/minecraft/profile/${uuid}`,
  );
  const textures = profile.properties.find((p) => p.name === 'textures');
  if (!textures) return null;
  const data = JSON.parse(Buffer.from(textures.value, 'base64').toString('utf8')) as {
    textures: { SKIN?: { url: string; metadata?: { model?: string } } };
  };
  const skin = data.textures.SKIN;
  if (!skin) return null;
  const res = await fetch(skin.url.replace(/^http:/, 'https:'), { headers: { 'User-Agent': USER_AGENT } });
  if (!res.ok) return null;
  const png = Buffer.from(await res.arrayBuffer());
  return { dataUrl: `data:image/png;base64,${png.toString('base64')}`, slim: skin.metadata?.model === 'slim' };
}

/** Standard-Skin (Steve) aus einer bereits installierten Minecraft-Version holen. */
function defaultSkin(): SkinInfo {
  try {
    for (const version of readdirSync(join(DATA_DIR, 'versions'))) {
      const jar = join(DATA_DIR, 'versions', version, `${version}.jar`);
      try {
        const entry = new AdmZip(jar).getEntry('assets/minecraft/textures/entity/player/wide/steve.png');
        if (entry) return { dataUrl: `data:image/png;base64,${entry.getData().toString('base64')}`, slim: false };
      } catch {
        // diese Version hat keine Jar – nächste probieren
      }
    }
  } catch {
    // noch nichts installiert
  }
  return { dataUrl: null, slim: false };
}

function offlineInfo(account: StoredAccount): SkinInfo {
  if (account.offlineSkinPng) {
    return { dataUrl: `data:image/png;base64,${account.offlineSkinPng}`, slim: !!account.offlineSkinSlim };
  }
  return defaultSkin();
}

export async function currentSkin(): Promise<SkinInfo> {
  const account = selectedAccount();
  if (account?.type === 'offline') return offlineInfo(account);
  const key = account ? `${account.type}:${account.uuid}` : 'none';
  const cached = cache.get(key);
  if (cached) return cached;

  let info: SkinInfo | null = null;
  if (account?.type === 'microsoft') info = await mojangSkin(account.uuid).catch(() => null);
  info ??= defaultSkin();
  if (info.dataUrl) cache.set(key, info);
  return info;
}

/** Speichert ein Skin-PNG für den gewählten Offline-Account. */
export async function saveOfflineSkin(filePath: string): Promise<SkinInfo> {
  const bytes = await readFile(filePath);
  return saveOfflineSkinPng(bytes);
}

export async function saveOfflineSkinPng(bytes: Buffer): Promise<SkinInfo> {
  const account = selectedAccount();
  if (!account || account.type !== 'offline') throw new LocalizedError('error.notLoggedIn');
  if (!isSkinPng(bytes)) throw new LocalizedError('error.invalidSkin');
  const png = bytes.toString('base64');
  saveAccountsFile((file) => {
    const target = file.accounts.find((a) => a.id === account.id);
    if (target) {
      target.offlineSkinPng = png;
      target.offlineSkinSlim = false;
    }
  });
  return offlineInfo(getAccountsFile().accounts.find((a) => a.id === account.id) ?? account);
}

export async function clearOfflineSkin(): Promise<SkinInfo> {
  const account = selectedAccount();
  if (account?.type === 'offline') {
    saveAccountsFile((file) => {
      const target = file.accounts.find((a) => a.id === account.id);
      if (target) {
        delete target.offlineSkinPng;
        delete target.offlineSkinSlim;
      }
    });
  }
  return currentSkin();
}

/** Schreibt das Offline-Cape-PNG in eine Datei für HORIZON_OFFLINE_CAPE. */
export async function offlineCapeFile(account: StoredAccount): Promise<{ path: string } | null> {
  if (!account.offlineCapePng) return null;
  const dir = join(DATA_DIR, 'horizon', 'offline-capes');
  await mkdir(dir, { recursive: true });
  const path = join(dir, `${account.id}.png`);
  await writeFile(path, Buffer.from(account.offlineCapePng, 'base64'));
  return { path };
}

/** Schreibt das Offline-Skin-PNG in eine Datei für HORIZON_OFFLINE_SKIN. */
export async function offlineSkinFile(account: StoredAccount): Promise<{ path: string; slim: boolean } | null> {
  if (!account.offlineSkinPng) return null;
  const dir = join(DATA_DIR, 'horizon', 'offline-skins');
  await mkdir(dir, { recursive: true });
  const path = join(dir, `${account.id}.png`);
  await writeFile(path, Buffer.from(account.offlineSkinPng, 'base64'));
  return { path, slim: !!account.offlineSkinSlim };
}
