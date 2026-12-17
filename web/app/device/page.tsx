import { cookies } from "next/headers";
import { redirect } from "next/navigation";
import { SESSION_COOKIE, loginPath, playerFromToken } from "../../modules/auth.ts";
import { db } from "../../modules/db.ts";

export const dynamic = "force-dynamic";

const MESSAGES: Record<string, string> = {
  valide: "Machine validée. Tu peux revenir au terminal.",
  refuse: "Code inconnu, expiré ou déjà validé.",
  attente: "Trop d’essais. Réessaie dans une minute.",
};

export default async function Device({ searchParams }: { searchParams: Promise<{ etat?: string }> }) {
  const player = await playerFromToken(await db(), (await cookies()).get(SESSION_COOKIE)?.value);
  if (!player) redirect(loginPath("/device"));
  const message = MESSAGES[(await searchParams).etat ?? ""];

  return (
    <main className="form">
      <h1>Valider une machine</h1>
      <p className="lead">
        Connecté en tant que <strong>{player.pseudo}</strong>. Ne valide qu’un code que tu viens de lancer toi-même
        avec <code>maxxer login</code> : la machine enverra ses chiffres à ton nom.
      </p>
      {message && <p role="status" className="notice">{message}</p>}
      <form method="post" action="/api/v1/device/approve">
        <label>
          Code affiché par maxxer
          <input name="user_code" required autoComplete="off" autoCapitalize="characters" />
        </label>
        <button type="submit">Valider</button>
      </form>
    </main>
  );
}
