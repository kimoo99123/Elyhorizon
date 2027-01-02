// Account-Verwaltung: Microsoft-Login im eigenen Fenster, Token-Erneuerung, Offline-Accounts.
import { BrowserWindow, session } from 'electron';
import { randomBytes, randomUUID, scryptSync, timingSafeEqual } from 'node:crypto';
import { LocalizedError, translate } from '../shared/i18n';
import type { AccountsState } from '../shared/types';
import type { MicrosoftLaunchAccount } from '../core/launch';
import {
  authorizeUrl,
  createPkce,
  exchangeCode,
  loginMinecraft,
  offlineUuid,
  REDIRECT_URI,
  refreshMicrosoft,
  type MinecraftSession,
} from '../core/microsoft';
import { MS_CLIENT_ID } from './constants';
import {
  DEV_MODE,
  getAccountsFile,
  getSettings,
  offlineWorkerKey,
  protect,
  saveAccountsFile,
  unprotect,
  type StoredAccount,
} from './store';

export function accountsState(): AccountsState {
  const file = getAccountsFile();
  return {
    accounts: file.accounts.map(({ id, type, name, uuid, passwordHash }) => ({ id, type, name, uuid, hasPassword: type === 'microsoft' || !!passwordHash })),
    selectedId: file.selectedId,
    offlineAllowed: true,
  };
}

function storeSession(existingId: string | null, msRefreshToken: string, s: MinecraftSession): void {
  saveAccountsFile((file) => {
    const id = existingId ?? file.accounts.find((a) => a.type === 'microsoft' && a.uuid === s.uuid)?.id ?? randomUUID();
    const account: StoredAccount = {
      id,
      type: 'microsoft',
      name: s.name,
      uuid: s.uuid,
      msRefreshToken: protect(msRefreshToken),
      mcAccessToken: protect(s.accessToken),
      mcExpiresAt: s.expiresAt,
      xuid: s.xuid,
    };
    file.accounts = [...file.accounts.filter((a) => a.id !== id), account];
    file.selectedId = id;
  });
}

/** Öffnet das Microsoft-Anmeldefenster und wartet auf den Code. */
function askForCode(parent: BrowserWindow, url: string, state: string): Promise<string> {
  return new Promise((resolve, reject) => {
    const win = new BrowserWindow({
      parent,
      modal: true,
      width: 520,
      height: 680,
      title: translate(getSettings().language, 'account.microsoft'),
      autoHideMenuBar: true,
      backgroundColor: '#ffffff',
      webPreferences: {
        // eigene, flüchtige Sitzung: keine Cookies bleiben im Launcher hängen
        session: session.fromPartition(`ms-login-${Date.now()}`),
        sandbox: true,
        contextIsolation: true,
        nodeIntegration: false,
      },
    });
    let done = false;
    const check = (target: string) => {
      if (!target.startsWith(REDIRECT_URI)) return;
      done = true;
      const params = new URL(target).searchParams;
      win.close();
      if (params.get('state') !== state) return reject(new LocalizedError('error.invalidResponse'));
      const code = params.get('code');
      if (code) resolve(code);
      else reject(params.get('error_description') ? new Error(params.get('error_description')!) : new LocalizedError('error.loginCancelled'));
    };
    win.webContents.on('will-redirect', (_e, target) => check(target));
    win.webContents.on('will-navigate', (_e, target) => check(target));
    win.webContents.on('did-navigate', (_e, target) => check(target));
    win.on('closed', () => {
      if (!done) reject(new LocalizedError('error.loginCancelled'));
    });
    void win.loadURL(url);
  });
}

export async function loginMicrosoft(parent: BrowserWindow): Promise<AccountsState> {
  if (!MS_CLIENT_ID) {
    throw new LocalizedError('error.noClientId');
  }
  const pkce = createPkce();
  const code = await askForCode(parent, authorizeUrl(MS_CLIENT_ID, pkce.challenge, pkce.state), pkce.state);
  const tokens = await exchangeCode(MS_CLIENT_ID, code, pkce.verifier);
  const mcSession = await loginMinecraft(tokens.accessToken);
  storeSession(null, tokens.refreshToken, mcSession);
  return accountsState();
}

function hashPassword(password: string, salt: string): string {
  return scryptSync(password, Buffer.from(salt, 'hex'), 32).toString('hex');
}

export function addOffline(name: string, password: string): AccountsState {
  if (!/^[A-Za-z0-9_]{3,16}$/.test(name)) throw new LocalizedError('error.invalidName');
  if (typeof password !== 'string' || password.length < 4 || password.length > 64) throw new LocalizedError('error.invalidPassword');
  const file = getAccountsFile();
  // A name that is already used by an offline account must never be reused or
  // signed in to. Reject before touching the stored accounts.
  if (file.accounts.some((a) => a.type === 'offline' && a.name.toLowerCase() === name.toLowerCase())) {
    throw new LocalizedError('error.nameTaken');
  }
  const id = randomUUID();
  const passwordSalt = randomBytes(16).toString('hex');
  saveAccountsFile((f) => {
    f.accounts.push({
      id,
      type: 'offline',
      name,
      uuid: offlineUuid(name),
      passwordSalt,
      passwordHash: hashPassword(password, passwordSalt),
      offlineWorkerKey: offlineWorkerKey(name),
    });
    f.selectedId = id;
  });
  return accountsState();
}

export function selectAccount(id: string, password?: string): AccountsState {
  const file = getAccountsFile();
  const account = file.accounts.find((a) => a.id === id);
  if (!account) throw new LocalizedError('error.notLoggedIn');
  // An offline account that has a password can only be selected with that exact
  // password. Never allow selecting it with a missing or different password,
  // even when it is already the selected account.
  if (account.type === 'offline' && account.passwordHash) {
    const candidate = typeof password === 'string' ? password : '';
    const salt = account.passwordSalt ?? '';
    const expected = Buffer.from(account.passwordHash, 'hex');
    const actual = Buffer.from(hashPassword(candidate, salt), 'hex');
    if (expected.length !== actual.length || !timingSafeEqual(expected, actual)) {
      throw new LocalizedError('error.wrongPassword');
    }
  }
  saveAccountsFile((f) => {
    f.selectedId = id;
  });
  return accountsState();
}

export function removeAccount(id: string): AccountsState {
  saveAccountsFile((file) => {
    file.accounts = file.accounts.filter((a) => a.id !== id);
    if (file.selectedId === id) file.selectedId = file.accounts[0]?.id ?? null;
  });
  return accountsState();
}

export function selectedAccount(): StoredAccount | null {
  const file = getAccountsFile();
  return file.accounts.find((a) => a.id === file.selectedId) ?? null;
}

/** Gültiger Minecraft-Token des gewählten Accounts (wird bei Bedarf erneuert). */
export async function validMinecraftToken(account: StoredAccount): Promise<string> {
  const token = unprotect(account.mcAccessToken);
  if (token && account.mcExpiresAt && account.mcExpiresAt - Date.now() > 5 * 60 * 1000) return token;

  const refresh = unprotect(account.msRefreshToken);
  if (!refresh || !MS_CLIENT_ID) throw new LocalizedError('error.reloginRequired');
  const tokens = await refreshMicrosoft(MS_CLIENT_ID, refresh);
  const mcSession = await loginMinecraft(tokens.accessToken);
  storeSession(account.id, tokens.refreshToken, mcSession);
  return mcSession.accessToken;
}

export async function launchAccount(): Promise<MicrosoftLaunchAccount> {
  const account = selectedAccount();
  if (!account || account.type !== 'microsoft') throw new LocalizedError('error.notLoggedIn');
  const accessToken = await validMinecraftToken(account);
  const fresh = selectedAccount();
  if (!fresh || fresh.id !== account.id || fresh.type !== 'microsoft') throw new LocalizedError('error.notLoggedIn');
  return { name: fresh.name, uuid: fresh.uuid, accessToken, xuid: fresh.xuid ?? '0', userType: 'msa' };
}
