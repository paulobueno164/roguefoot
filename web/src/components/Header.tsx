export function Header({ career }: { career: string }) {
  return (
    <div className="rf-header">
      <span className="rf-logo">rogueFoot</span>
      <span className="rf-tagline">DIVISION 4 · ROAD TO PROMOTION</span>
      <span className="rf-spacer" />
      <span className="rf-career">{career}</span>
    </div>
  );
}
