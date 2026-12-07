import { db } from "../../../../../modules/db.ts";
import { deviceCode } from "../../../../../modules/players.ts";

export async function POST(request: Request) {
  return deviceCode(await db(), request);
}
