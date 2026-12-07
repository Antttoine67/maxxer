import { reviewSignals } from "../../../../../modules/admin.ts";
import { db } from "../../../../../modules/db.ts";

export async function POST(request: Request) {
  return reviewSignals(await db(), request);
}
