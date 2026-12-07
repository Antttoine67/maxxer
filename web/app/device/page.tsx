export default function Device() {
  return (
    <main>
      <h1>Valider une machine</h1>
      <form method="post" action="/api/v1/device/approve" style={{ display: "grid", gap: "0.75rem" }}>
        <label>
          Code affiché par maxxer
          <input name="user_code" required autoComplete="off" style={{ display: "block", width: "100%" }} />
        </label>
        <label>
          Secret administrateur
          <input name="secret" type="password" required style={{ display: "block", width: "100%" }} />
        </label>
        <button type="submit">Valider</button>
      </form>
    </main>
  );
}
