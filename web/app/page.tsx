import { PlayerCard, format } from "../components/PlayerCard.tsx";
import { Companion } from "../components/Companion.tsx";
import { Terminal } from "../components/Terminal.tsx";
import { DIVISIONS, division, leaderboard } from "../modules/boards.ts";
import { db } from "../modules/db.ts";
import { FORMULA } from "../modules/score.ts";

export const dynamic = "force-dynamic";

function SectionHead({ round, title, children }: { round: string; title: string; children?: React.ReactNode }) {
  return (
    <div className="sec-head">
      <div>
        <div className="round">{round}</div>
        <h2 className="disp">{title}</h2>
      </div>
      {children && <p>{children}</p>}
    </div>
  );
}

export default async function Home() {
  const all = await leaderboard(await db());
  const players = all.filter((p) => !p.open);
  const open = all.filter((p) => p.open);
  const podium = players.slice(0, 3);
  return (
    <main>
      <section className="hero">
        <div className="kicker">Saison 0 · le jeu où tricher ne sert à rien</div>
        <h1 className="disp">
          maxxer<span>Montre comment tu pilotes ton IA</span>
        </h1>
        <p className="goal">
          Chaque jour où tu codes avec <b>Claude Code, Codex, Antigravity ou Cursor</b> fait grimper ta carte. Ton faucon
          évolue avec elle.
        </p>
        <div className="duo">
          <Terminal title="~/maxxer — maxxer inspect">
            <span className="cm"># exactement ce qui partirait, rien de plus</span>
            {"\n"}
            <span className="s">$</span> maxxer inspect{"\n"}
            {"{ "}
            <span className="k">"tokens"</span>: <span className="n">…</span>,{"\n  "}
            <span className="k">"messages"</span>: <span className="n">…</span>,{"\n  "}
            <span className="k">"contenu_des_conversations"</span>: <span className="n">jamais</span>
            {" }"}
          </Terminal>
          <div className="board">
            <h4>Tableau des scores · le duel de tête</h4>
            {players.length < 2 ? (
              <p>Il faut deux joueurs pour un duel. Prends la place.</p>
            ) : (
              <>
                <div className="versus">
                  <a href={`/joueur/${players[0].pseudo}`}>
                    <strong className="disp first">{format(players[0].tokens)}</strong>
                    <span>{players[0].pseudo}</span>
                  </a>
                  <em className="disp">vs</em>
                  <a href={`/joueur/${players[1].pseudo}`}>
                    <strong className="disp second">{format(players[1].tokens)}</strong>
                    <span>{players[1].pseudo}</span>
                  </a>
                </div>
                <p>{format(players[0].tokens - players[1].tokens)} points les séparent.</p>
              </>
            )}
          </div>
        </div>
        <a className="cta" href="#rejoindre">Obtenir ma carte</a>
      </section>

      <SectionHead round="Round 01 · Classement" title="Le podium">
        Bouge la souris sur les cartes.
      </SectionHead>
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
          <SectionHead round="Round 02 · La suite" title="La course continue" />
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
          <SectionHead round="Hors classement" title="Open">
            Chiffres inhabituels : visibles ici, hors du classement tant qu’ils ne sont pas vérifiés.
          </SectionHead>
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

      <section id="formes">
        <SectionHead round="Round 03 · Évolution" title="Cinq formes">
          Une forme par division. Elles se gagnent, elles ne s’achètent pas.
        </SectionHead>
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
        <SectionHead round="Round final" title="Réclame ta place">
          Pour l’instant sur invitation, avec le programme compilé depuis le code source.
        </SectionHead>
        <Terminal title="~/maxxer — rejoindre">
          <span className="s">$</span> export MAXXER_API_URL=https://adresse-du-site{"\n"}
          <span className="s">$</span> maxxer cursor on <span className="cm"># seulement si tu utilises Cursor</span>
          {"\n"}
          <span className="s">$</span> maxxer inspect   <span className="cm"># voir exactement ce qui partirait</span>
          {"\n"}
          <span className="s">$</span> maxxer login     <span className="cm"># connecter ta machine</span>
          {"\n"}
          <span className="s">$</span> maxxer sync      <span className="cm"># envoyer</span>
        </Terminal>
        <div className="insight">
          <div className="who">Règle du jeu · tokens pilotés</div>
          <p>
            Chaque message que tu écris débloque {format(FORMULA.quota)} tokens comptés en entier. Au-delà, ils comptent
            pour un dixième : une ferme à tokens ne gagne rien.
          </p>
        </div>
        <p className="note">
          Jamais de prompts, de réponses, de code, de chemins ni d’adresses e-mail : seulement des compteurs, des noms de
          modèles et des empreintes illisibles.
        </p>
        <p className="note">
          Codex, Antigravity et Cursor sont expérimentaux : leurs chiffres n’ont pas encore été vérifiés sur de vrais
          comptes. Cursor est désactivé par défaut, car il faut lire ton jeton de session ; il n’est envoyé qu’à
          cursor.com, jamais à maxxer.
        </p>
      </section>
    </main>
  );
}
