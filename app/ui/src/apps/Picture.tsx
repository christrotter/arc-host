import type { Match } from '../types.ts';
import { useApp } from './useApps.ts';

/** An app's own picture, a globe for a site, or a plain square until there's one. */
export function Picture({ match }: { match: Match }) {
  const app = useApp(match);
  if (match.domain) return <Globe />;
  return app?.icon ? <img className="picture" src={app.icon} alt="" /> : <Blank />;
}

const Blank = () => (
  <svg className="picture" viewBox="0 0 28 28" aria-hidden="true">
    <rect x="4" y="4" width="20" height="20" rx="4" fill="none" stroke="currentColor" strokeWidth="2" opacity="0.5" />
  </svg>
);

const Globe = () => (
  <svg className="picture" viewBox="0 0 28 28" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden="true">
    <circle cx="14" cy="14" r="10" />
    <ellipse cx="14" cy="14" rx="4.4" ry="10" />
    <path d="M4 14h20M5.6 8.6h16.8M5.6 19.4h16.8" />
  </svg>
);
