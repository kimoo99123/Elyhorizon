export interface OfflineWorkerResponse {
  session?: string;
  key?: string;
  expires_in?: number;
}

export interface OfflineWorkerAuth {
  session: string;
  expiresIn: number;
}

export class OfflineWorkerAuthError extends Error {}

export async function signInOfflineWorker(
  name: string,
  savedKey: string | undefined,
  post: (body: { name: string; key?: string }) => Promise<OfflineWorkerResponse>,
  saveKey: (key: string) => void,
): Promise<OfflineWorkerAuth> {
  let key = savedKey;
  const rememberKey = (next: string | undefined) => {
    if (next && next !== key) {
      key = next;
      saveKey(next);
    }
  };

  let response = await post(key ? { name, key } : { name });
  rememberKey(response.key);

  if (!response.session && key) {
    response = await post({ name, key });
    rememberKey(response.key);
  }
  if (!response.session) throw new OfflineWorkerAuthError('Offline cosmetics sign-in returned no session.');

  return { session: response.session, expiresIn: response.expires_in ?? 3600 };
}
