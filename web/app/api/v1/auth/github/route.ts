import { startLogin } from "../../../../../modules/auth.ts";

export function GET(request: Request) {
  return startLogin(request);
}

export const dynamic = "force-dynamic";
