// SPEC-PATCH-FORMAT-V2 R5b: a whole patch in a URL, `p<base64url(deflate-raw(JSON))>`.
// Server share ids never start with "p".
const PREFIX = 'p';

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

/** The JSON the token holds, or null when it is not a well-formed token. */
export async function decodePatchToken(token: string): Promise<unknown> {
  if (!isPatchToken(token)) return null;
  try {
    return JSON.parse(
      new TextDecoder().decode(
        await pipe(unb64url(token.slice(PREFIX.length)), new DecompressionStream('deflate-raw')),
      ),
    );
  } catch {
    return null;
  }
}
