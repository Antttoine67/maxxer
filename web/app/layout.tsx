import "./globals.css";

export const metadata = {
  title: "maxxer — le classement des devs qui pilotent leur IA",
  description: "Compare ton usage de Claude Code. Seuls des chiffres quittent ta machine.",
};

export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="fr">
      <body>
        <div className="page">
          <header>
            <a className="logo" href="/">ma<span>xx</span>er</a>
            <nav>
              <a href="/#classement">Classement</a>
              <a href="/#rejoindre">Rejoindre</a>
              <a href="/#vie-privee">Vie privée</a>
            </nav>
          </header>
          {children}
        </div>
      </body>
    </html>
  );
}
