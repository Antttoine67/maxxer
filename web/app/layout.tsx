import "./globals.css";

export const metadata = {
  title: "maxxer : ta carte de pilote d’IA",
  description: "Compare ton usage de l’IA pour coder. Seuls des chiffres quittent ta machine.",
};

export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="fr">
      <body>
        <header className="hud">
          <div className="wrap">
            <a className="logo" href="/">
              MAXX<b>ER</b> // S0
            </a>
            <span className="live">
              <i />
              LIVE
            </span>
            <nav>
              <a href="/#classement">Classement</a>
              <a href="/#formes">Formes</a>
              <a href="/#rejoindre">Obtenir ma carte</a>
            </nav>
          </div>
        </header>
        <div className="wrap page">{children}</div>
      </body>
    </html>
  );
}
