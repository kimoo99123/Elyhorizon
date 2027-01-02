// Mojang session-hash helper for the King Client cosmetics Worker (Horizon auth v2).
// The Minecraft access token goes to Mojang only; the Worker sees the nonce it gave us and the server hash.
import { createHash } from 'node:crypto';

function javaHexDigest(digest: Buffer): string {
  const negative = (digest[0] & 0x80) !== 0;
  const magnitude = Buffer.from(digest);
  if (negative) {
    let carry = 1;
    for (let i = magnitude.length - 1; i >= 0; i--) {
      const v = (~magnitude[i] & 0xff) + carry;
      magnitude[i] = v & 0xff;
      carry = v >> 8;
    }
  }
  const hex = magnitude.toString('hex').replace(/^0+/, '') || '0';
  return negative ? `-${hex}` : hex;
}

export function deriveServerId(nonce: string): string | null {
  if (!/^[0-9a-f]{40}$/.test(nonce)) return null;
  const hash = createHash('sha1');
  hash.update(Buffer.from('horizon-cosmetics-auth/v2\0', 'utf8'));
  hash.update(Buffer.from(nonce, 'hex'));
  return javaHexDigest(hash.digest());
}
