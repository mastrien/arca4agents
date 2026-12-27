export const SETTINGS_PATHS = (
  <>
    <circle cx="12" cy="12" r="3" />
    <path d="M18.9 10.3L21.5 10.6L21.5 13.4L18.9 13.7L18.1 15.7L19.7 17.7L17.7 19.7L15.7 18.1L13.7 18.9L13.4 21.5L10.6 21.5L10.3 18.9L8.3 18.1L6.3 19.7L4.3 17.7L5.9 15.7L5.1 13.7L2.5 13.4L2.5 10.6L5.1 10.3L5.9 8.3L4.3 6.3L6.3 4.3L8.3 5.9L10.3 5.1L10.6 2.5L13.4 2.5L13.7 5.1L15.7 5.9L17.7 4.3L19.7 6.3L18.1 8.3Z" />
  </>
);

export const PARTY_HAT_PATHS = (
  <>
    <circle cx="12" cy="3" r="1.3" />
    <path d="M12 4.3L5 19c4.5 2 9.5 2 14 0L12 4.3z" />
    <path d="M8.5 12c2.3 1 4.7 1 7 0" />
    <path d="M7 15.5c3.3 1.2 6.7 1.2 10 0" />
    <path d="M4 6l1.5 1.5M20 6l-1.5 1.5M3.5 11H5M19 11h1.5" />
  </>
);

const ICONS = {
  folder: <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />,
  history: (
    <>
      <path d="M3 12a9 9 0 1 0 3-6.7" />
      <path d="M3 4v4h4" />
      <path d="M12 8v4l3 2" />
    </>
  ),
  clock: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 7v5l3 2" />
    </>
  ),
  note: (
    <>
      <path d="M6 3h8l4 4v14H6z" />
      <path d="M9 12h6M9 16h6" />
    </>
  ),
  close: <path d="M6 6l12 12M18 6L6 18" />,
  check: <path d="M5 12l5 5L20 7" />,
  repeat: (
    <>
      <path d="M20 12a8 8 0 1 1-2.3-5.7" />
      <path d="M20 4v5h-5" />
    </>
  ),
  flame: (
    <path d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z" />
  ),
  bot: (
    <>
      <rect x="5" y="8" width="14" height="11" rx="3" />
      <path d="M12 4v4M9 13h.01M15 13h.01" />
    </>
  ),
  chart: (
    <>
      <path d="M4 20h16" />
      <path d="M7 16v-5M12 16V6M17 16v-8" />
    </>
  ),
  phone: (
    <>
      <rect x="7" y="2" width="10" height="20" rx="2" />
      <path d="M11 18h2" />
    </>
  ),
  calendar: (
    <>
      <rect x="3" y="4" width="18" height="17" rx="2" />
      <path d="M8 2v4M16 2v4M3 10h18" />
    </>
  ),
  party: PARTY_HAT_PATHS,
  sun: (
    <>
      <circle cx="12" cy="12" r="4" />
      <path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
    </>
  ),
  moon: <path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8Z" />,
  monitor: (
    <>
      <rect x="2" y="3" width="20" height="14" rx="2" />
      <path d="M8 21h8M12 17v4" />
    </>
  ),
  decision: (
    <>
      <path d="M12 3v18" />
      <path d="M8 21h8" />
      <path d="M5 7h14" />
      <path d="M2 15l3-8 3 8a3.5 3.5 0 0 1-6 0Z" />
      <path d="M16 15l3-8 3 8a3.5 3.5 0 0 1-6 0Z" />
    </>
  ),
  edit: <path d="M4 20l1-4.5L16.5 4a2.1 2.1 0 0 1 3 3L8 18.5 4 20ZM14.5 6l3.5 3.5" />,
  trash: <path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5" />,
  menu: <path d="M4 7h16M4 12h16M4 17h16" />,
  chevron: <path d="M6 9l6 6 6-6" />,
  settings: SETTINGS_PATHS,
  lock: (
    <>
      <rect x="5" y="11" width="14" height="10" rx="2" />
      <path d="M8 11V7a4 4 0 0 1 8 0v4" />
    </>
  ),
  unlock: (
    <>
      <rect x="5" y="11" width="14" height="10" rx="2" />
      <path d="M8 11V7a4 4 0 0 1 7.6-1.7" />
    </>
  ),
} satisfies Record<string, React.ReactNode>;

export type IconName = keyof typeof ICONS;

export function Icon({ name, size = 18 }: { name: IconName; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {ICONS[name]}
    </svg>
  );
}

export function ArcaMark({ size = 28 }: { size?: number }) {
  return (
    <svg className="mark" width={size} height={size} viewBox="0 0 12.7 12.7" aria-hidden="true">
      <circle
        cx="6.3499999"
        cy="6.3499999"
        r="4.9857421"
        fill="var(--ground)"
        stroke="var(--accent)"
        strokeWidth="0.352"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        fill="var(--accent)"
        d="M 8.3761448,5.9760613 A 1.7202544,1.7202544 0 0 0 7.1707552,6.4703316 1.7202544,1.7202544 0 0 0 8.3761448,6.9646019 1.7202544,1.7202544 0 0 0 9.4828015,6.5599786 L 11.274532,6.513338 9.5809287,6.4697259 A 1.7202544,1.7202544 0 0 0 8.3761448,5.9760613 Z"
      />
      <path
        fill="var(--accent)"
        d="M 4.3601986,5.9760613 A 1.7202544,1.7202544 0 0 0 3.1566261,6.4685144 L 1.4254685,6.513338 3.2535419,6.5605844 A 1.7202544,1.7202544 0 0 0 3.2541475,6.5611902 1.7202544,1.7202544 0 0 0 4.3601986,6.9646019 1.7202544,1.7202544 0 0 0 5.5655882,6.4703316 1.7202544,1.7202544 0 0 0 4.3601986,5.9760613 Z"
      />
      <path
        fill="var(--accent)"
        d="M 6.3681717,3.2569689 A 1.7202544,1.7202544 0 0 0 5.8739013,4.4623585 1.7202544,1.7202544 0 0 0 6.2894276,5.582341 L 6.3681712,8.6170156 6.4469148,5.582341 A 1.7202544,1.7202544 0 0 0 6.862442,4.4623585 1.7202544,1.7202544 0 0 0 6.3681717,3.2569689 Z"
      />
    </svg>
  );
}
