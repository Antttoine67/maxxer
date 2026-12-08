export function Terminal({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div className="term">
      <div className="bar" aria-hidden="true">
        <i />
        <i />
        <i />
        <span>{title}</span>
      </div>
      <pre>{children}</pre>
    </div>
  );
}
