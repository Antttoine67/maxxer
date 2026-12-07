// Recalcul des scores au démarrage puis chaque minute (AD-5 : au moins tous les quarts d'heure).
export async function register() {
  if (process.env.NEXT_RUNTIME !== "nodejs") return;
  const { db } = await import("./modules/db.ts");
  const { recompute, thresholds } = await import("./modules/score.ts");
  if (!thresholds()) console.warn("MAXXER_SIGNALS absent ou incomplet : aucun contrôle anti-triche.");
  let busy = false;
  const run = async () => {
    if (busy) return;
    busy = true;
    try {
      await recompute(await db());
    } catch (error) {
      console.error("recalcul des scores :", (error as Error).message);
    } finally {
      busy = false;
    }
  };
  setInterval(run, 60_000).unref();
  await run();
}
