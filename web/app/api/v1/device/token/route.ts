import { db } from "../../../../../modules/db.ts";
import { deviceToken } from "../../../../../modules/players.ts";

export async function POST(request: Request) {
  return deviceToken(await db(), request);
}
