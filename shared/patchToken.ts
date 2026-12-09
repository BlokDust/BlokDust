// SPEC-PATCH-FORMAT-V2 R5b: a whole patch in a URL, `p<base64url(deflate-raw(JSON))>`.
// Server share ids never start with "p".
const PREFIX = 'p';
/** SPEC-PATCH-FORMAT-V2 R6. */
export const MAX_PATCH_BYTES = 64 * 1024;
/** More than any patch whose token fits in a URL; less than a small token can inflate to. */
const MAX_LINK_PATCH_BYTES = 1024 * 1024;

/** The inflated bytes, or null once they pass `limit`, read no further. */
async function inflate(bytes: Uint8Array, limit: number): Promise<Uint8Array | null> {
  const reader = new Blob([bytes.slice()])
    .stream()
    .pipeThrough(new DecompressionStream('deflate-raw'))
    .getReader();
  const chunks: Uint8Array[] = [];
  let size = 0;
  for (let read = await reader.read(); !read.done; read = await reader.read()) {
    size += read.value.byteLength;
    if (size > limit) {
      await reader.cancel();
      return null;
    }
    chunks.push(read.value);
  }
  const out = new Uint8Array(size);
  let at = 0;
  for (const chunk of chunks) {
    out.set(chunk, at);
    at += chunk.byteLength;
  }
  return out;
}

async function pipe(
  bytes: Uint8Array,
  stream: CompressionStream | DecompressionStream,
): Promise<Uint8Array> {
  const out = new Blob([bytes.slice()]).stream().pipeThrough(stream);
  return new Uint8Array(await new Response(out).arrayBuffer());
}
const b64url = (bytes: Uint8Array) =>
  btoa(String.fromCharCode(...bytes))
    .replace(/\+/g, '-')
    .replace(/\//g, '_')
    .replace(/=+$/, '');
const unb64url = (token: string) =>
  Uint8Array.from(atob(token.replace(/-/g, '+').replace(/_/g, '/')), (char) => char.charCodeAt(0));

export const isPatchToken = (token: string) => token.startsWith(PREFIX);

export async function encodePatchToken(patch: unknown): Promise<string> {
  return (
    PREFIX +
    b64url(
      await pipe(
        new TextEncoder().encode(JSON.stringify(patch)),
        new CompressionStream('deflate-raw'),
      ),
    )
  );
}

/** The JSON the token holds, or null when it is not a well-formed token a URL could carry. */
export async function decodePatchToken(token: string): Promise<unknown> {
  if (!isPatchToken(token)) return null;
  try {
    const json = await inflate(unb64url(token.slice(PREFIX.length)), MAX_LINK_PATCH_BYTES);
    return json && JSON.parse(new TextDecoder().decode(json));
  } catch {
    return null;
  }
}
