export default async function Connection({ searchParams }: { searchParams: Promise<{ echec?: string }> }) {
  const failed = (await searchParams).echec !== undefined;
  return (
    <main className="form">
      <h1>Connexion</h1>
      {failed && (
        <p role="status" className="notice">
          La connexion avec GitHub n’a pas abouti. Aucun compte n’a été créé.
        </p>
      )}
      <p className="lead">maxxer ne lit que ton profil GitHub public : ton identifiant et ton nom.</p>
      <p>
        <a className="button" href="/api/v1/auth/github">Se connecter avec GitHub</a>
      </p>
    </main>
  );
}
