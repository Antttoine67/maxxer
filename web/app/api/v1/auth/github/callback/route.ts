import { callback } from "../../../../../../modules/auth.ts";
import { db } from "../../../../../../modules/db.ts";

export async function GET(request: Request) {
  return callback(await db(), request);
}

export const dynamic = "force-dynamic";
