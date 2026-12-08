import { notFound } from "next/navigation";
import { Companion } from "../../../components/Companion.tsx";
import { Activity, format, points, shares } from "../../../components/stats.tsx";
import { activity, division, leaderboard } from "../../../modules/boards.ts";
import { db } from "../../../modules/db.ts";

export const dynamic = "force-dynamic";

export default async function PlayerPage({ params }: { params: Promise<{ pseudo: string }> }) {
  const { pseudo } = await params;
  const base = await db();
  const all = await leaderboard(base);
  const player = all.find((p) => p.pseudo === pseudo);
  if (!player) notFound();
  // Les rangs et les divisions ne comptent que les joueurs classés.
  const players = all.filter((p) => !p.open);
  const index = players.indexOf(player);
  const above = players[index - 1];
  const tier = player.open ? "Bronze" : division(index, players.length);
  const days = (await activity(base, 30)).get(player.pseudo) ?? Array<number>(30).fill(0);

  return (
    <main className="player">
      <a className="back" href="/#classement">Retour au classement</a>
      <section className="identity">
        <span className="falcon" style={{ viewTransitionName: `falcon-${player.pseudo}` }}>
          <Companion division={tier} />
        </span>
        <div>
          <h1>{player.pseudo}</h1>
          <p>
            {player.open ? "En vérification" : `${index === 0 ? "1er" : `${index + 1}e`} sur ${players.length}, ${tier}`}
          </p>
        </div>
      </section>
      <dl className="figures">
        <div>
          <dt>Points</dt>
          <dd>{format(player.tokens)}</dd>
        </div>
        <div>
          <dt>Messages écrits</dt>
          <dd>{format(player.messages)}</dd>
        </div>
        <div>
          <dt>Jours actifs sur 30</dt>
          <dd>{days.filter((d) => d > 0).length}</dd>
        </div>
      </dl>
      <p className="goal">
        {player.open
          ? "Ses chiffres attendent une vérification."
          : above
            ? `Il manque ${points(above.tokens - player.tokens)} pour passer devant ${above.pseudo}.`
            : "Personne devant."}
      </p>
      <h2>Les 30 derniers jours</h2>
      <Activity days={days} max={Math.max(1, ...days)} large />
      {player.tools.length > 0 && (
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
      <p className="actions">
        <a className="button" href="/#fonctionnement">Essayer de passer devant</a>
      </p>
    </main>
  );
}
