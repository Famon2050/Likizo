export function PageHeader({ title, subtitle }: { title: string; subtitle: string }) {
  return (
    <div>
      <h1 className="text-h1 font-bold tracking-tight text-ink-900">{title}</h1>
      <p className="text-body text-ink-500 mt-1">{subtitle}</p>
    </div>
  );
}
