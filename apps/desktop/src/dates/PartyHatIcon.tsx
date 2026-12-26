import { PARTY_HAT_PATHS } from "../ui/icons";

export function PartyHatIcon({ size = 14 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {PARTY_HAT_PATHS}
    </svg>
  );
}
