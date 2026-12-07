// Revue des signaux : lister, puis lever à la main (INV-7).
import type { Db } from "./db.ts";
import { readBody } from "./http.ts";
import { isAdmin } from "./players.ts";
import { clearSignals, openSignals, recompute } from "./score.ts";

export async function reviewSignals(db: Db, request: Request): Promise<Response> {
  const form = new URLSearchParams((await readBody(request, 4096))?.toString("utf8") ?? "");
  const reply = (status: number, text: string) =>
    new Response(text, { status, headers: { "Content-Type": "text/plain; charset=utf-8" } });
  if (!isAdmin(form.get("secret") ?? "")) return reply(403, "Secret refusé.");
  const pseudo = form.get("pseudo")?.trim();
  const type = form.get("type")?.trim();
  let done = "";
  if (pseudo && type) {
    done = `Signaux levés : ${await clearSignals(db, pseudo, type)}.\n\n`;
    await recompute(db);
  }
  const lines = (await openSignals(db)).map(
    (s) => `${s.player}  ${s.type}  ${s.strong ? "fort" : "faible"}  ${s.day === "1970-01-01" ? "" : s.day}`,
  );
  return reply(200, done + (lines.length ? lines.join("\n") : "Aucun signal en attente."));
}
