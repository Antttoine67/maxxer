import { db } from "../../../../../modules/db.ts";
import { deleteAccount } from "../../../../../modules/players.ts";

export async function POST(request: Request) {
  return deleteAccount(await db(), request);
}
