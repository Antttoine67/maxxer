import { cookies } from "next/headers";
import { redirect } from "next/navigation";
import { SESSION_COOKIE, loginPath, playerFromToken } from "../../modules/auth.ts";
import { db } from "../../modules/db.ts";
import { machinesOf } from "../../modules/players.ts";

export const dynamic = "force-dynamic";

const MESSAGES: Record<string, string> = {
  revoquee: "Machine révoquée : ses prochains envois seront refusés.",
  introuvable: "Cette machine n’est pas à toi, ou n’existe plus.",
  confirmer: "Coche la case pour confirmer la suppression.",
};

const date = new Intl.DateTimeFormat("fr-FR", { dateStyle: "long", timeZone: "UTC" });

export default async function Profile({ searchParams }: { searchParams: Promise<{ etat?: string }> }) {
  const base = await db();
  const player = await playerFromToken(base, (await cookies()).get(SESSION_COOKIE)?.value);
  if (!player) redirect(loginPath("/profil"));
  const machines = await machinesOf(base, player.id);
  const message = MESSAGES[(await searchParams).etat ?? ""];

  return (
    <main className="form account">
      <h1>Mon compte</h1>
      <p className="lead">
        Connecté avec GitHub en tant que <strong>{player.pseudo}</strong>, inscrit le {date.format(player.created_at)}.
      </p>
      {message && <p role="status" className="notice">{message}</p>}
      <p>
        <a href={`/joueur/${encodeURIComponent(player.pseudo)}`}>Mon profil public</a>
      </p>
      <p className="hint">Visible environ une minute après le premier relevé d’une machine active.</p>

      <h2>Mes machines</h2>
      {machines.length === 0 ? (
        <p className="hint">
          Aucune machine. Lance <code>maxxer login</code>, puis valide le code sur <a href="/device">cette page</a>.
        </p>
      ) : (
        <ul className="machines">
          {machines.map((m, i) => (
            <li key={m.id}>
              <span>
                <strong>Machine {i + 1}</strong>
                <small>
                  Enregistrée le {date.format(m.created_at)} · {m.revoked ? "révoquée" : "active"}
                </small>
              </span>
              {!m.revoked && (
                <form method="post" action="/api/v1/machines/revoke">
                  <input type="hidden" name="machine" value={m.id} />
                  <button type="submit" className="button quiet">Révoquer</button>
                </form>
              )}
            </li>
          ))}
        </ul>
      )}

      <h2>Session</h2>
      <form method="post" action="/api/v1/auth/logout">
        <button type="submit" className="button quiet">Se déconnecter</button>
      </form>

      <h2>Supprimer mon compte</h2>
      <p className="hint">
        Efface ton compte, tes machines, tes relevés, tes scores et tes signaux. Rien ne peut être récupéré.
      </p>
      <form method="post" action="/api/v1/account/delete">
        <label className="check">
          <input type="checkbox" name="confirm" value="yes" required />
          Je veux supprimer mon compte et toutes mes données.
        </label>
        <button type="submit">Supprimer mon compte</button>
      </form>
    </main>
  );
}
