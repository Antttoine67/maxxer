import { notFound } from "next/navigation";
import { PlayerCard, format, shares, toolName } from "../../../components/PlayerCard.tsx";
import { Terminal } from "../../../components/Terminal.tsx";
import { division, leaderboard } from "../../../modules/boards.ts";
import { db } from "../../../modules/db.ts";

export const dynamic = "force-dynamic";

export default async function PlayerPage({ params }: { params: Promise<{ pseudo: string }> }) {
  const { pseudo } = await params;
  const all = await leaderboard(await db());
  const found = all.find((p) => p.pseudo === pseudo);
  if (!found) notFound();
  // Les rangs et les divisions ne comptent que Ranked.
  const players = all.filter((p) => !p.open);
  const index = players.indexOf(found);
  const player = found;
  const above = players[index - 1];
  return (
    <main className="solo">
      <PlayerCard
        {...player}
        rank={player.open ? undefined : index + 1}
        division={player.open ? "Bronze" : division(index, players.length)}
      />
      <p className="goal">
        {player.open
          ? "En Open : chiffres en attente de vérification."
          : above
            ? `Plus que ${format(above.tokens - player.tokens)} points pour passer devant ${above.pseudo}.`
            : "En tête du classement."}
      </p>
      {player.tools.length > 0 && (
        <table className="split">
          <caption>D’où viennent les points</caption>
          <tbody>
            {shares(player.tools).map((t) => (
              <tr key={t.tool}>
                <th scope="row" className={`tool-${t.tool}`}>{toolName(t.tool)}</th>
                <td>{format(t.tokens)}</td>
                <td>{t.label}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <Terminal title="défi">
        <span className="n">
          {player.pseudo} est {player.open ? "en Open" : `${division(index, players.length)} #${index + 1}`}
        </span>
        {"\n"}Tu penses faire mieux ?{"\n"}
        <span className="s">$</span> maxxer login{"\n"}
        <span className="s">$</span> maxxer sync
      </Terminal>
      <a className="cta" href="/#rejoindre">Bats {player.pseudo}</a>
    </main>
  );
}
