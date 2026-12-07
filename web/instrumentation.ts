// Recalcul des scores au démarrage puis chaque minute (AD-5 : au moins tous les quarts d'heure).
export async function register() {
  if (process.env.NEXT_RUNTIME !== "nodejs") return;
  const { db } = await import("./modules/db.ts");
  const { recompute, thresholds } = await import("./modules/score.ts");
  if (!thresholds()) console.warn("MAXXER_SIGNALS absent ou incomplet : aucun contrôle anti-triche.");
  const run = async () => recompute(await db()).catch((e) => console.error("recalcul des scores :", e.message));
  setInterval(run, 60_000).unref();
  await run();
}
