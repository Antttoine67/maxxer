import { logout } from "../../../../../modules/auth.ts";
import { db } from "../../../../../modules/db.ts";

export async function POST(request: Request) {
  return logout(await db(), request);
}
