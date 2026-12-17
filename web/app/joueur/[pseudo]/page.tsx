import { notFound, redirect } from "next/navigation";
import { Companion } from "../../../components/Companion.tsx";
import { Activity, format, points, shares } from "../../../components/stats.tsx";
import { activity, profile } from "../../../modules/boards.ts";
import { db } from "../../../modules/db.ts";

export const dynamic = "force-dynamic";

export default async function PlayerPage({ params }: { params: Promise<{ pseudo: string }> }) {
  const { pseudo } = await params;
  const base = await db();
  const found = await profile(base, pseudo);
  if (!found) notFound();
  // Les noms GitHub ne distinguent pas la casse : une seule adresse par joueur.
  if (found.pseudo !== pseudo) redirect(`/joueur/${encodeURIComponent(found.pseudo)}`);
  const { player, standing, history } = found;
  const tier = standing.kind === "ranked" ? standing.division : "Bronze";
  const days = (await activity(base, 30)).get(found.pseudo) ?? Array<number>(30).fill(0);
  const place =
    standing.kind === "ranked"
      ? `${standing.rank === 1 ? "1er" : `${standing.rank}e`} sur ${standing.of}, ${tier}`
      : standing.kind === "open"
        ? "En vérification"
        : "Pas encore classé";

  return (
    <main className="player">
      <a className="back" href="/#classement">Retour au classement</a>
      <section className="identity">
        <span className="falcon" style={{ viewTransitionName: `falcon-${found.pseudo}` }}>
          <Companion division={tier} />
        </span>
        <div>
          <h1>{found.pseudo}</h1>
          <p>{place}</p>
        </div>
      </section>
      <dl className="figures">
        <div>
          <dt>Points</dt>
          <dd>{format(player?.tokens ?? 0)}</dd>
        </div>
        <div>
          <dt>Tokens bruts</dt>
          <dd>{format(player?.raw ?? 0)}</dd>
        </div>
        <div>
          <dt>Messages écrits</dt>
          <dd>{format(player?.messages ?? 0)}</dd>
        </div>
        <div>
          <dt>Jours actifs sur 30</dt>
          <dd>{days.filter((d) => d > 0).length}</dd>
        </div>
      </dl>
      <p className="goal">
        {standing.kind === "open"
          ? "Ses chiffres attendent une vérification."
          : standing.kind === "unranked"
            ? "Seul l’usage à partir du jour d’inscription est classé. Rien encore depuis."
            : standing.above
              ? `Il manque ${points(standing.above.tokens - player!.tokens)} pour passer devant ${standing.above.pseudo}.`
              : "Personne devant."}
      </p>
      <h2>Les 30 derniers jours</h2>
      <Activity days={days} max={Math.max(1, ...days)} large />
      {player && player.tools.length > 0 && (
        <>
          <h2>D’où viennent les points</h2>
          <table className="split">
            <tbody>
              {shares(player.tools).map((t) => (
                <tr key={t.tool}>
                  <th scope="row" className={`tool-${t.tool}`}>{t.name}</th>
                  <td className="gauge">
                    <span className={`tool-${t.tool}`} style={{ width: `${t.percent}%` }} />
                  </td>
                  <td>{format(t.tokens)}</td>
                  <td>{t.label}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
      {history.days > 0 && (
        <section className="history">
          <h2>Avant l’inscription</h2>
          <p className="hint">Déclaré, non vérifié, non classé.</p>
          <dl className="figures">
            <div>
              <dt>Points</dt>
              <dd>{format(history.tokens)}</dd>
            </div>
            <div>
              <dt>Tokens bruts</dt>
              <dd>{format(history.raw)}</dd>
            </div>
            <div>
              <dt>Jours d’usage</dt>
              <dd>{history.days}</dd>
            </div>
          </dl>
        </section>
      )}
      <p className="actions">
        <a className="button" href="/#fonctionnement">Essayer de passer devant</a>
      </p>
    </main>
  );
}
