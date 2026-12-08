import { Bricolage_Grotesque, Instrument_Sans } from "next/font/google";
import "./globals.css";

const display = Bricolage_Grotesque({ subsets: ["latin"], variable: "--display" });
const text = Instrument_Sans({ subsets: ["latin"], variable: "--text" });

export const metadata = {
  title: "maxxer : ta carte de pilote d’IA",
  description: "Compare ton usage de l’IA pour coder. Seuls des chiffres quittent ta machine.",
};

export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="fr" className={`${display.variable} ${text.variable}`}>
      <body>
        <div className="page">
          <header>
            <a className="logo" href="/">maxxer</a>
            <nav>
              <a href="/#classement">Classement</a>
              <a href="/#rejoindre">Obtenir ma carte</a>
            </nav>
          </header>
          {children}
        </div>
      </body>
    </html>
  );
}
