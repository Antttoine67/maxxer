import { division, leaderboard } from "../modules/boards.ts";
import { db } from "../modules/db.ts";

export const dynamic = "force-dynamic";

const compact = new Intl.NumberFormat("fr-FR", { notation: "compact", maximumFractionDigits: 1 });

export default async function Home() {
  const players = await leaderboard(await db());
  return (
    <main>
      <h1>
        Qui <em>maxxe</em> vraiment son IA ?
      </h1>
      <p className="lead">
        Le classement des devs qui codent avec Claude Code. Un petit programme open source compte ton usage ; seuls des
        chiffres quittent ta machine.
      </p>

      <h2 id="classement">Classement</h2>
      {players.length === 0 ? (
        <div className="empty">Personne n’est encore classé. La première place est libre.</div>
      ) : (
        <div className="table">
          <table>
            <thead>
              <tr>
                <th>#</th>
                <th>Joueur</th>
                <th>Division</th>
                <th className="num">Tokens</th>
                <th className="num">Messages</th>
              </tr>
            </thead>
            <tbody>
              {players.map((p, i) => (
                <tr key={p.pseudo}>
                  <td>{i + 1}</td>
                  <td>{p.pseudo}</td>
                  <td>
                    <span className={`badge ${division(i, players.length)}`}>{division(i, players.length)}</span>
                  </td>
                  <td className="num">{compact.format(p.tokens)}</td>
                  <td className="num">{compact.format(p.messages)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <p className="note">
        Classement provisoire : tokens d’entrée, de sortie et d’écriture de cache depuis l’inscription. Pas encore de
        contrôle anti-triche.
      </p>

      <h2 id="rejoindre">Rejoindre</h2>
      <p className="lead">Pour l’instant sur invitation, depuis le code source.</p>
      <pre>
        {`export MAXXER_API_URL=https://adresse-du-site
maxxer inspect   # voir exactement ce qui partirait
maxxer login     # connecter ta machine
maxxer sync      # envoyer`}
      </pre>

      <h2 id="vie-privee">Vie privée</h2>
      <p className="lead">
        Jamais de prompts, de réponses, de code, de chemins ni d’adresses e-mail. Des compteurs par jour, des noms de
        modèles et des empreintes illisibles. <code>maxxer inspect</code> affiche l’envoi à l’octet près.
      </p>
    </main>
  );
}
