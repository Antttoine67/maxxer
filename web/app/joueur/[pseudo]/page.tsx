import { notFound } from "next/navigation";
import { PlayerCard, format } from "../../../components/PlayerCard.tsx";
import { division, leaderboard } from "../../../modules/boards.ts";
import { db } from "../../../modules/db.ts";

export const dynamic = "force-dynamic";

export default async function PlayerPage({ params }: { params: Promise<{ pseudo: string }> }) {
  const { pseudo } = await params;
  const players = await leaderboard(await db());
  const index = players.findIndex((p) => p.pseudo === pseudo);
  if (index < 0) notFound();
  const player = players[index];
  const above = players[index - 1];
  return (
    <main className="solo">
      <PlayerCard {...player} rank={index + 1} division={division(index, players.length)} />
      <p className="goal">
        {above
          ? `Plus que ${format(above.tokens - player.tokens)} tokens pour passer devant ${above.pseudo}.`
          : "En tête du classement."}
      </p>
      <a className="cta" href="/#rejoindre">Obtenir ma carte</a>
    </main>
  );
}
