import { db } from "../../../../../modules/db.ts";
import { revoke } from "../../../../../modules/players.ts";

export async function POST(request: Request) {
  return revoke(await db(), request);
}
