export default function Admin() {
  return (
    <main className="form">
      <h1>Signaux</h1>
      <p className="lead">Laisse pseudo et type vides pour voir la liste.</p>
      <form method="post" action="/api/v1/admin/signals">
        <label>
          Secret administrateur
          <input name="secret" type="password" required />
        </label>
        <label>
          Pseudo à blanchir
          <input name="pseudo" />
        </label>
        <label>
          Type de signal à lever
          <input name="type" />
        </label>
        <button type="submit">Envoyer</button>
      </form>
    </main>
  );
}
