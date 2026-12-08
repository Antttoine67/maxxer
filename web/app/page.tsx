import { PlayerCard, format } from "../components/PlayerCard.tsx";
import { Companion } from "../components/Companion.tsx";
import { DIVISIONS, division, leaderboard } from "../modules/boards.ts";
import { db } from "../modules/db.ts";
import { FORMULA } from "../modules/score.ts";

export const dynamic = "force-dynamic";

export default async function Home() {
  const all = await leaderboard(await db());
  const players = all.filter((p) => !p.open);
  const open = all.filter((p) => p.open);
  const podium = players.slice(0, 3);
  return (
    <main>
      <section className="hero">
        <h1>Montre comment tu pilotes ton IA</h1>
        <p className="lead">
          Chaque jour où tu codes avec Claude Code, Codex, Antigravity ou Cursor fait grimper ta carte. Ton faucon évolue
          avec elle.
        </p>
        <a className="cta" href="#rejoindre">Obtenir ma carte</a>
      </section>

      <section id="classement" className="podium" aria-label="Les trois premiers">
        {podium.length === 0 ? (
          <PlayerCard pseudo="Ta place est libre" division="Bronze" />
        ) : (
          podium.map((p, i) => (
            <a key={p.pseudo} href={`/joueur/${p.pseudo}`} className={`step step-${i + 1}`}>
              <PlayerCard {...p} rank={i + 1} division={division(i, players.length)} />
            </a>
          ))
        )}
      </section>

      {players.length > 3 && (
        <section>
          <h2>La course continue</h2>
          <ol className="list" start={4}>
            {players.slice(3, 100).map((p, i) => {
              const index = i + 3;
              const above = players[index - 1];
              const tier = division(index, players.length);
              return (
                <li key={p.pseudo}>
                  <a href={`/joueur/${p.pseudo}`}>
                    <span className="place">{index + 1}</span>
                    <span className="avatar">
                      <Companion division={tier} />
                    </span>
                    <span className="who">
                      <strong>{p.pseudo}</strong>
                      <small>
                        à {format(above.tokens - p.tokens)} points de {above.pseudo}
                      </small>
                    </span>
                    <span className="score">{format(p.tokens)}</span>
                  </a>
                </li>
              );
            })}
          </ol>
        </section>
      )}

      {open.length > 0 && (
        <section>
          <h2>Open</h2>
          <p className="lead">Chiffres inhabituels : visibles ici, hors du classement tant qu’ils ne sont pas vérifiés.</p>
          <ul className="list">
            {open.slice(0, 20).map((p) => (
              <li key={p.pseudo}>
                <a href={`/joueur/${p.pseudo}`} className="plain">
                  <strong>{p.pseudo}</strong>
                  <span className="score">{format(p.tokens)}</span>
                </a>
              </li>
            ))}
          </ul>
        </section>
      )}

      <section>
        <h2>Cinq formes à débloquer</h2>
        <ol className="evolution">
          {[...DIVISIONS].reverse().map((d) => (
            <li key={d} className={d}>
              <Companion division={d} />
              <span>{d}</span>
            </li>
          ))}
        </ol>
      </section>

      <section id="rejoindre">
        <h2>Obtenir ma carte</h2>
        <p className="lead">Pour l’instant sur invitation, avec le programme compilé depuis le code source.</p>
        <pre>
          {`export MAXXER_API_URL=https://adresse-du-site
maxxer cursor on # seulement si tu utilises Cursor
maxxer inspect   # voir exactement ce qui partirait
maxxer login     # connecter ta machine
maxxer sync      # envoyer`}
        </pre>
        <p className="note">
          Codex, Antigravity et Cursor sont expérimentaux : leurs chiffres n’ont pas encore été vérifiés sur de vrais
          comptes. Cursor est désactivé par défaut, car il faut lire ton jeton de session ; il n’est envoyé qu’à
          cursor.com, jamais à maxxer.
        </p>
        <p className="note">
          Jamais de prompts, de réponses, de code, de chemins ni d’adresses e-mail : seulement des compteurs, des noms de
          modèles et des empreintes illisibles. Score : chaque message que tu écris débloque{" "}
          {format(FORMULA.quota)} tokens comptés en entier ; au-delà, ils comptent pour un dixième.
        </p>
      </section>
    </main>
  );
}
