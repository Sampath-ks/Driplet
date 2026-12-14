// Icons for dock slots. Real app icons come later (see taskbar/apps.rs);
// until then each app gets a letter tile in a colour derived from its name.

const PALETTE = ["#ff9f0a", "#30d158", "#0a84ff", "#bf5af2", "#ff375f", "#64d2ff", "#ffd60a", "#ac8e68"];

function hash(text: string): number {
  let h = 0;
  for (let i = 0; i < text.length; i++) h = (h * 31 + text.charCodeAt(i)) | 0;
  return Math.abs(h);
}

export function AppIcon({ name }: { name: string }) {
  const color = PALETTE[hash(name.toLowerCase()) % PALETTE.length];
  return (
    <span className="letter-tile" style={{ background: color }}>
      {name.charAt(0).toUpperCase()}
    </span>
  );
}

export function StartGlyph() {
  return (
    <svg viewBox="0 0 24 24" width="100%" height="100%" aria-hidden>
      <rect x="2" y="2" width="9.2" height="9.2" rx="1.6" fill="currentColor" />
      <rect x="12.8" y="2" width="9.2" height="9.2" rx="1.6" fill="currentColor" />
      <rect x="2" y="12.8" width="9.2" height="9.2" rx="1.6" fill="currentColor" />
      <rect x="12.8" y="12.8" width="9.2" height="9.2" rx="1.6" fill="currentColor" />
    </svg>
  );
}
