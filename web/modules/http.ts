export const MAX_BODY = 1 << 20;

export function apiError(status: number, code: string, message: string, extra = {}): Response {
  return Response.json({ error: { code, message }, ...extra }, { status });
}

/** Corps de la requête, ou `null` s'il dépasse `max` octets. */
export async function readBody(request: Request, max = MAX_BODY): Promise<Buffer | null> {
  const chunks: Uint8Array[] = [];
  let size = 0;
  for await (const chunk of request.body ?? []) {
    size += chunk.byteLength;
    if (size > max) return null;
    chunks.push(chunk);
  }
  return Buffer.concat(chunks);
}

export function parseJson(body: Buffer | null): any {
  try {
    return body ? JSON.parse(body.toString("utf8")) : null;
  } catch {
    return null;
  }
}
