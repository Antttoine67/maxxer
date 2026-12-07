import { db } from "../../../../../modules/db.ts";
import { approve } from "../../../../../modules/players.ts";

export async function POST(request: Request) {
  return approve(await db(), request);
}
