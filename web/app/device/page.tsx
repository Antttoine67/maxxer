export default function Device() {
  return (
    <main className="form">
      <h1>Valider une machine</h1>
      <form method="post" action="/api/v1/device/approve">
        <label>
          Code affiché par maxxer
          <input name="user_code" required autoComplete="off" />
        </label>
        <label>
          Pseudo dans le classement
          <input name="pseudo" required pattern="[A-Za-z0-9_\-]{2,20}" />
        </label>
        <label>
          Secret administrateur
          <input name="secret" type="password" required />
        </label>
        <button type="submit">Valider</button>
      </form>
    </main>
  );
}
