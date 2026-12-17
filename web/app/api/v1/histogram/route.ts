import { histogramResponse } from "../../../../modules/boards.ts";
import { db } from "../../../../modules/db.ts";

export const dynamic = "force-dynamic";

export async function GET() {
  return histogramResponse(await db());
}
