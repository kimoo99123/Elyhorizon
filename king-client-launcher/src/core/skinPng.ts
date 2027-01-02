function pngDimensions(bytes: Buffer): [number, number] | null {
  if (bytes.length < 24) return null;
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  if (!bytes.subarray(0, 8).equals(signature) || bytes.toString('ascii', 12, 16) !== 'IHDR') return null;
  return [bytes.readUInt32BE(16), bytes.readUInt32BE(20)];
}

/** Existing local offline-skin formats. */
export function isSkinPng(bytes: Buffer): boolean {
  if (bytes.length > 2 * 1024 * 1024) return false;
  const dimensions = pngDimensions(bytes);
  return dimensions?.[0] === 64 && (dimensions[1] === 64 || dimensions[1] === 32);
}

/** Formats and size accepted by POST /v1/skin. */
export function isWorkerSkinPng(bytes: Buffer): boolean {
  if (bytes.length > 512 * 1024) return false;
  const dimensions = pngDimensions(bytes);
  return (
    (dimensions?.[0] === 64 && (dimensions[1] === 64 || dimensions[1] === 32)) ||
    (dimensions?.[0] === 128 && dimensions[1] === 128)
  );
}
