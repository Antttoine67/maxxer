import { db } from "../../../../modules/db.ts";
import { receiveReport } from "../../../../modules/ingest.ts";

export async function POST(request: Request) {
  return receiveReport(await db(), request);
}
