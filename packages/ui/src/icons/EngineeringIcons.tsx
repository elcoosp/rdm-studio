// 44 Custom Engineering Icons + Workflow Icons + Brand Emblem
// Ported verbatim from mockups/icons-sheet.html (32) and mockups/icons-sheet-v2.html (12)
// 24x24 optical grid, 1px stroke, #0F172A ink + var(--color-accent) for accent paths

import type { SVGProps } from "react";

type IconProps = SVGProps<SVGSVGElement> & {
  size?: number;
  className?: string;
};

function Svg({ size = 22, className, children, ...props }: IconProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className={className}
      {...props}
    >
      {children}
    </svg>
  );
}

// ============================================================
// SECTIONS (EN 10365 / 10210 / 10056)
// ============================================================

export function ProfileIpe({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M6 4h12v2.5h-4.75v11H18V20H6v-2.5h4.75v-11H6V4Z" />
    </Svg>
  );
}

export function ProfileHea({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M4 4h16v3h-6.5v10H20v3H4v-3h6.5V7H4V4Z" />
    </Svg>
  );
}

export function ProfileUpn({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M7 4h10v2.75H9.75v10.5H17V20H7V4Z" />
    </Svg>
  );
}

export function ProfileChs({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <circle cx="12" cy="12" r="8" />
      <circle cx="12" cy="12" r="5" />
    </Svg>
  );
}

export function ProfileRhs({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="4" y="5" width="16" height="14" rx="1" />
      <rect x="7" y="8" width="10" height="8" />
    </Svg>
  );
}

export function ProfileAngle({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M6 4h3v13h11v3H6V4Z" />
    </Svg>
  );
}

// ============================================================
// SUPPORTS & RELEASES (RDM 7 Library)
// ============================================================

export function SupportFixed({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="7" y1="5" x2="7" y2="19" />
      <line x1="7" y1="12" x2="19" y2="12" />
      <line x1="4" y1="7" x2="7" y2="5" />
      <line x1="4" y1="11" x2="7" y2="9" />
      <line x1="4" y1="15" x2="7" y2="13" />
      <line x1="4" y1="19" x2="7" y2="17" />
    </Svg>
  );
}

export function SupportPinned({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <circle cx="12" cy="7" r="1.75" />
      <polygon points="12,8.75 7,17 17,17" />
      <line x1="4" y1="17" x2="20" y2="17" />
      <line x1="6" y1="20" x2="8.5" y2="17" />
      <line x1="10.5" y1="20" x2="13" y2="17" />
      <line x1="15" y1="20" x2="17.5" y2="17" />
    </Svg>
  );
}

export function SupportRoller({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <circle cx="12" cy="6.5" r="1.75" />
      <polygon points="12,8.25 7.5,15 16.5,15" />
      <circle cx="9.25" cy="17.25" r="1.75" />
      <circle cx="14.75" cy="17.25" r="1.75" />
      <line x1="4" y1="19.5" x2="20" y2="19.5" />
    </Svg>
  );
}

export function SupportSlider({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="7" x2="20" y2="7" />
      <rect x="7.5" y="9.5" width="9" height="5" rx="0.75" />
      <line x1="4" y1="17" x2="20" y2="17" />
    </Svg>
  );
}

export function SupportSpring({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="7" y1="4" x2="17" y2="4" />
      <polyline
        points="12,4 12,6.5 9,8 15,10.5 9,13 15,15.5 12,17 12,19.5"
        stroke="var(--color-accent)"
      />
      <line x1="5" y1="19.5" x2="19" y2="19.5" />
    </Svg>
  );
}

export function ReleaseHinge({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="12" x2="13.5" y2="12" />
      <circle cx="15.75" cy="12" r="2.25" />
      <circle cx="20" cy="12" r="1.25" fill="currentColor" />
    </Svg>
  );
}

export function SupportReaction({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="8" x2="20" y2="8" />
      <line x1="8.5" y1="19" x2="8.5" y2="11" stroke="var(--color-accent)" />
      <polyline points="6.25,13.25 8.5,11 10.75,13.25" stroke="var(--color-accent)" />
      <line x1="15.5" y1="19" x2="15.5" y2="11" stroke="var(--color-accent)" />
      <polyline points="13.25,13.25 15.5,11 17.75,13.25" stroke="var(--color-accent)" />
    </Svg>
  );
}

// ============================================================
// LOADS (EN 1991)
// ============================================================

export function NodalPointLoad({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="12" y1="4" x2="12" y2="14.5" stroke="var(--color-accent)" />
      <polyline points="9,11.5 12,14.5 15,11.5" stroke="var(--color-accent)" />
      <circle cx="12" cy="18.25" r="2.25" />
    </Svg>
  );
}

export function UniformBeamLoad({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="6" x2="20" y2="6" stroke="var(--color-accent)" />
      <line x1="6" y1="6" x2="6" y2="15" stroke="var(--color-accent)" />
      <polyline points="4.5,13.25 6,15 7.5,13.25" stroke="var(--color-accent)" />
      <line x1="10" y1="6" x2="10" y2="15" stroke="var(--color-accent)" />
      <polyline points="8.5,13.25 10,15 11.5,13.25" stroke="var(--color-accent)" />
      <line x1="14" y1="6" x2="14" y2="15" stroke="var(--color-accent)" />
      <polyline points="12.5,13.25 14,15 15.5,13.25" stroke="var(--color-accent)" />
      <line x1="18" y1="6" x2="18" y2="15" stroke="var(--color-accent)" />
      <polyline points="16.5,14 18,15.5 19.5,14" stroke="var(--color-accent)" />
      <line x1="4" y1="18" x2="20" y2="18" />
    </Svg>
  );
}

export function TrapezoidalLoad({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="11" x2="20" y2="5" stroke="var(--color-accent)" />
      <line x1="6" y1="10.25" x2="6" y2="15.5" stroke="var(--color-accent)" />
      <line x1="10" y1="8.75" x2="10" y2="15.5" stroke="var(--color-accent)" />
      <line x1="14" y1="7.25" x2="14" y2="15.5" stroke="var(--color-accent)" />
      <line x1="18" y1="5.75" x2="18" y2="15.5" stroke="var(--color-accent)" />
      <polyline points="16.5,14 18,15.5 19.5,14" stroke="var(--color-accent)" />
      <line x1="4" y1="18.5" x2="20" y2="18.5" />
    </Svg>
  );
}

export function SpanPointLoad({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="12" y1="4.5" x2="12" y2="14.5" stroke="var(--color-accent)" />
      <polyline points="9.25,11.75 12,14.5 14.75,11.75" stroke="var(--color-accent)" />
      <circle cx="4.5" cy="18" r="1.75" />
      <circle cx="19.5" cy="18" r="1.75" />
      <line x1="6.25" y1="18" x2="17.75" y2="18" />
    </Svg>
  );
}

export function TorqueMoment({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="12" x2="14" y2="12" />
      <path d="M10.5 6.5A6.5 6.5 0 1 1 8.5 17" stroke="var(--color-accent)" />
      <polyline points="8.5,5 10.5,6.5 9,8.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function SelfWeightGravity({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="6" y="4.5" width="12" height="9" rx="1" />
      <circle cx="12" cy="9" r="1.25" fill="var(--color-accent)" stroke="var(--color-accent)" />
      <line x1="12" y1="10.25" x2="12" y2="19.5" stroke="var(--color-accent)" />
      <polyline points="9.5,17 12,19.5 14.5,17" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function DynamicAcceleration({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="8.5" x2="9" y2="8.5" />
      <line x1="3" y1="12" x2="8" y2="12" />
      <line x1="4" y1="15.5" x2="9" y2="15.5" />
      <line x1="10.5" y1="12" x2="20" y2="12" stroke="var(--color-accent)" />
      <polyline points="16.5,8.5 20,12 16.5,15.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function ThermalLoadIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M8.5 13.2V6a1.75 1.75 0 1 1 3.5 0v7.2a3 3 0 1 1-3.5 0Z" />
      <circle
        cx="10.25"
        cy="15.5"
        r="1.25"
        fill="var(--color-accent)"
        stroke="var(--color-accent)"
      />
      <line x1="10.25" y1="8.5" x2="10.25" y2="14.25" stroke="var(--color-accent)" />
      <line x1="15" y1="8.5" x2="19.5" y2="8.5" stroke="var(--color-accent)" />
      <polyline points="17.5,6.5 19.5,8.5 17.5,10.5" stroke="var(--color-accent)" />
      <line x1="15" y1="14.5" x2="19.5" y2="14.5" stroke="var(--color-accent)" />
      <polyline points="17.5,12.5 19.5,14.5 17.5,16.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

// ============================================================
// CAD & EC3 ICONS
// ============================================================

export function LocalAxes({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="9" y1="15" x2="9" y2="4.5" />
      <polyline points="6.75,6.75 9,4.5 11.25,6.75" />
      <line x1="9" y1="15" x2="19.5" y2="15" />
      <polyline points="17.25,12.75 19.5,15 17.25,17.25" />
      <line x1="9" y1="15" x2="4.5" y2="19.5" />
      <polyline points="4.5,16.5 4.5,19.5 7.5,19.5" />
      <circle cx="9" cy="15" r="1.5" fill="var(--color-accent)" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function MagneticSnap({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M7.5 4.5v5a4.5 4.5 0 0 0 9 0v-5" />
      <line x1="6.5" y1="7" x2="8.5" y2="7" stroke="var(--color-accent)" />
      <line x1="15.5" y1="7" x2="17.5" y2="7" stroke="var(--color-accent)" />
      <line x1="12" y1="16.5" x2="12" y2="20.5" stroke="var(--color-accent)" />
      <line x1="10" y1="18.5" x2="14" y2="18.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function MergeNodes({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <circle cx="4.5" cy="12" r="2" />
      <circle cx="19.5" cy="12" r="2" />
      <circle cx="12" cy="12" r="1.75" fill="var(--color-accent)" stroke="var(--color-accent)" />
      <polyline points="8,10 10,12 8,14" stroke="var(--color-accent)" />
      <polyline points="16,10 14,12 16,14" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function SectionCut({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="4" y="9" width="16" height="6" rx="0.75" />
      <line
        x1="12"
        y1="4.5"
        x2="12"
        y2="19.5"
        stroke="var(--color-accent)"
        strokeDasharray="2.5 2.5"
      />
    </Svg>
  );
}

export function FlexuralBuckling({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line
        x1="9"
        y1="4.5"
        x2="9"
        y2="19.5"
        stroke="var(--color-ink-muted)"
        strokeDasharray="2 2"
      />
      <path d="M9 4.5C15.5 8.5 15.5 15.5 9 19.5" stroke="var(--color-accent)" />
      <line x1="7" y1="19.5" x2="11" y2="19.5" />
    </Svg>
  );
}

export function LateralTorsionalBuckling({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="6" y1="19" x2="16" y2="19" />
      <line x1="11" y1="19" x2="14.5" y2="6.5" stroke="var(--color-accent)" />
      <line x1="9.5" y1="5.25" x2="19.5" y2="7.75" stroke="var(--color-accent)" />
      <polyline points="17.5,4.25 19.75,5.75 17.75,7.25" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function DeflectionLimit({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line
        x1="4.5"
        y1="8"
        x2="19.5"
        y2="8"
        stroke="var(--color-ink-muted)"
        strokeDasharray="2 2"
      />
      <path d="M4.5 8Q12 18.5 19.5 8" stroke="var(--color-accent)" />
      <circle cx="4.5" cy="8" r="1.5" fill="currentColor" />
      <circle cx="19.5" cy="8" r="1.5" fill="currentColor" />
    </Svg>
  );
}

export function ModalVibration({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="12" x2="20" y2="12" stroke="var(--color-ink-muted)" strokeDasharray="2 2" />
      <path d="M4 12C6.5 5 9.5 5 12 12C14.5 19 17.5 19 20 12" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function LoadCombination({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polyline points="12,6 5.5,6 10,12 5.5,18 12,18" />
      <line x1="17" y1="6" x2="17" y2="18" stroke="var(--color-accent)" />
      <polyline points="14.5,15.5 17,18 19.5,15.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function RollAngle({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M5 6h6v1.5H8.75v9H11V18H5v-1.5h2.25v-9H5V6Z" />
      <path d="M15.5 7.5A6.5 6.5 0 0 1 15.5 16.5" stroke="var(--color-accent)" />
      <polyline points="14,6 15.5,7.5 13.75,8.75" stroke="var(--color-accent)" />
    </Svg>
  );
}

// ============================================================
// V2 ICONS (12) — from mockups/icons-sheet-v2.html
// ============================================================

export function BeamSegment({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <circle cx="5.5" cy="17.5" r="2.25" />
      <circle cx="18.5" cy="6.5" r="2.25" />
      <line x1="7.2" y1="16.05" x2="16.8" y2="7.95" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function NodePin({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="12" y1="4.5" x2="12" y2="7.5" stroke="var(--color-ink-muted)" />
      <line x1="12" y1="16.5" x2="12" y2="19.5" stroke="var(--color-ink-muted)" />
      <line x1="4.5" y1="12" x2="7.5" y2="12" stroke="var(--color-ink-muted)" />
      <line x1="16.5" y1="12" x2="19.5" y2="12" stroke="var(--color-ink-muted)" />
      <circle cx="12" cy="12" r="2.25" fill="var(--color-accent)" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function PortalFrameIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polyline points="5.5,17 5.5,6.5 18.5,6.5 18.5,17" stroke="var(--color-accent)" />
      <circle cx="5.5" cy="6.5" r="1.5" fill="currentColor" />
      <circle cx="18.5" cy="6.5" r="1.5" fill="currentColor" />
      <line x1="3" y1="17" x2="8" y2="17" />
      <line x1="4" y1="19.5" x2="6" y2="17" />
      <line x1="6.5" y1="19.5" x2="8.5" y2="17" />
      <polygon points="18.5,17 16,20.5 21,20.5" />
    </Svg>
  );
}

export function WarrenTrussIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="7.5" x2="20" y2="7.5" />
      <line x1="6" y1="16.5" x2="18" y2="16.5" />
      <polyline
        points="4,7.5 7.2,16.5 10.4,7.5 13.6,16.5 16.8,7.5 20,16.5"
        stroke="var(--color-accent)"
      />
      <circle cx="4" cy="7.5" r="1.25" fill="currentColor" />
      <circle cx="20" cy="7.5" r="1.25" fill="currentColor" />
    </Svg>
  );
}

export function ContinuousBeamIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="10" x2="20" y2="10" stroke="var(--color-accent)" />
      <polygon points="5.5,10 3.5,14.5 7.5,14.5" />
      <polygon points="12,10 10,14.5 14,14.5" />
      <polygon points="18.5,10 16.5,14.5 20.5,14.5" />
      <line x1="3" y1="17" x2="21" y2="17" />
    </Svg>
  );
}

export function CantileverBracketIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="6" y1="4.5" x2="6" y2="19.5" />
      <line x1="3.5" y1="6.5" x2="6" y2="9" />
      <line x1="3.5" y1="10.5" x2="6" y2="13" />
      <line x1="3.5" y1="14.5" x2="6" y2="17" />
      <line x1="6" y1="8" x2="19" y2="8" stroke="var(--color-accent)" />
      <line x1="6" y1="14" x2="13.5" y2="8" stroke="var(--color-accent)" />
      <line x1="18.5" y1="10.5" x2="18.5" y2="16.5" />
      <polyline points="16.5,14.5 18.5,16.5 20.5,14.5" />
    </Svg>
  );
}

export function PitchedRoofPortalIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polyline points="5,18 5,9.5 12,5 19,9.5 19,18" stroke="var(--color-accent)" />
      <circle cx="5" cy="9.5" r="1.25" fill="currentColor" />
      <circle cx="12" cy="5" r="1.25" fill="currentColor" />
      <circle cx="19" cy="9.5" r="1.25" fill="currentColor" />
      <line x1="3" y1="18" x2="7" y2="18" />
      <line x1="17" y1="18" x2="21" y2="18" />
    </Svg>
  );
}

export function BracedBuildingFrameIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="6" y="4.5" width="12" height="14.5" stroke="var(--color-accent)" />
      <line x1="6" y1="9.5" x2="18" y2="9.5" stroke="var(--color-accent)" />
      <line x1="6" y1="14.5" x2="18" y2="14.5" stroke="var(--color-accent)" />
      <line x1="6" y1="9.5" x2="18" y2="14.5" />
      <line x1="18" y1="9.5" x2="6" y2="14.5" />
      <line x1="4" y1="19" x2="20" y2="19" />
    </Svg>
  );
}

export function LiftingBeamIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <circle cx="12" cy="4.75" r="1.5" />
      <polyline points="6.5,10.5 12,6.25 17.5,10.5" />
      <line x1="4.5" y1="10.5" x2="19.5" y2="10.5" stroke="var(--color-accent)" />
      <line x1="7" y1="10.5" x2="7" y2="16.5" stroke="var(--color-accent)" />
      <line x1="17" y1="10.5" x2="17" y2="16.5" stroke="var(--color-accent)" />
      <path d="M5.75 16.5a1.5 1.5 0 1 0 2.5 1.1" />
      <path d="M15.75 16.5a1.5 1.5 0 1 0 2.5 1.1" />
    </Svg>
  );
}

export function WindLoadIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="18.5" y1="4.5" x2="18.5" y2="19.5" />
      <line x1="4.5" y1="7.5" x2="15" y2="7.5" stroke="var(--color-accent)" />
      <polyline points="12.75,5.25 15,7.5 12.75,9.75" stroke="var(--color-accent)" />
      <line x1="6" y1="12" x2="15" y2="12" stroke="var(--color-accent)" />
      <polyline points="12.75,9.75 15,12 12.75,14.25" stroke="var(--color-accent)" />
      <line x1="4.5" y1="16.5" x2="15" y2="16.5" stroke="var(--color-accent)" />
      <polyline points="12.75,14.25 15,16.5 12.75,18.75" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function SnowLoadIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="12" y1="4" x2="12" y2="15.5" stroke="var(--color-accent)" />
      <line x1="7" y1="6.85" x2="17" y2="12.65" stroke="var(--color-accent)" />
      <line x1="17" y1="6.85" x2="7" y2="12.65" stroke="var(--color-accent)" />
      <polyline points="10.25,5.5 12,7 13.75,5.5" stroke="var(--color-accent)" />
      <polyline points="10.25,14 12,12.5 13.75,14" stroke="var(--color-accent)" />
      <line x1="4" y1="18.5" x2="20" y2="18.5" />
    </Svg>
  );
}

export function MassWeightIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <circle cx="12" cy="5.75" r="1.75" stroke="var(--color-accent)" />
      <path d="M6.5 8.5h11l1.25 10.5H5.25L6.5 8.5Z" />
      <line x1="9" y1="14" x2="15" y2="14" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function ConcreteBeamIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="6" y="4.5" width="12" height="15" rx="0.75" />
      <rect
        x="8.25"
        y="6.75"
        width="7.5"
        height="10.5"
        stroke="var(--color-accent)"
        strokeDasharray="2 2"
      />
      <circle cx="9" cy="16.75" r="1.25" fill="var(--color-accent)" stroke="var(--color-accent)" />
      <circle cx="12" cy="16.75" r="1.25" fill="var(--color-accent)" stroke="var(--color-accent)" />
      <circle cx="15" cy="16.75" r="1.25" fill="var(--color-accent)" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function TimberBeamIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="6" y="4.5" width="12" height="15" rx="0.75" />
      <line x1="6" y1="8.25" x2="18" y2="8.25" stroke="var(--color-accent)" />
      <line x1="6" y1="12" x2="18" y2="12" stroke="var(--color-accent)" />
      <line x1="6" y1="15.75" x2="18" y2="15.75" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function SteelJointIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="7.5" y1="4.5" x2="7.5" y2="19.5" />
      <line x1="10.5" y1="6" x2="10.5" y2="18" stroke="var(--color-accent)" />
      <line x1="10.5" y1="9" x2="19.5" y2="9" />
      <line x1="10.5" y1="15" x2="19.5" y2="15" />
      <line x1="5.5" y1="8" x2="12.5" y2="8" stroke="var(--color-accent)" />
      <line x1="5.5" y1="16" x2="12.5" y2="16" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function SurfaceSlab({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="5" y="5" width="14" height="14" rx="1" />
      <line x1="5" y1="12" x2="19" y2="12" stroke="var(--color-accent)" />
      <line x1="12" y1="5" x2="12" y2="19" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function SurfacePressure({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="6" y="5" width="12" height="14" rx="1" />
      <line x1="12" y1="5" x2="12" y2="19" stroke="var(--color-accent)" />
      <line x1="4" y1="11" x2="20" y2="11" stroke="var(--color-accent)" />
      <polyline points="9,8 12,5 15,8" stroke="var(--color-accent)" />
      <polyline points="9,16 12,19 15,16" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function VolumetricMesh({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polygon points="4,10 13,5 20,8 20,15 11,20 4,17" />
      <polyline points="4,10 11,13 20,8" />
      <line x1="11" y1="13" x2="11" y2="20" />
    </Svg>
  );
}

export function WireframeMesh({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <circle cx="5" cy="12" r="2.25" />
      <circle cx="19" cy="12" r="2.25" />
      <line x1="7.25" y1="12" x2="16.75" y2="12" />
    </Svg>
  );
}

// ============================================================
// WORKFLOW ICONS (Step Navigation)
// ============================================================

export function IconPlay({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M7 5l12 7-12 7z" />
    </Svg>
  );
}

export function IconPlus({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M12 5v14M5 12h14" />
    </Svg>
  );
}

export function IconTrash({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14" />
    </Svg>
  );
}

export function IconFrame({ size = 22, ...props }: IconProps) {
  return <VolumetricMesh size={size} {...props} />;
}

export function IconSupport({ size = 22, ...props }: IconProps) {
  return <SupportFixed size={size} {...props} />;
}

export function IconLoad({ size = 22, ...props }: IconProps) {
  return <NodalPointLoad size={size} {...props} />;
}

export function IconResults({ size = 22, ...props }: IconProps) {
  return <SectionCut size={size} {...props} />;
}

export function IconReport({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="4" y="4" width="16" height="16" rx="2" />
      <line x1="8" y1="10" x2="16" y2="10" stroke="var(--color-accent)" />
      <line x1="8" y1="14" x2="14" y2="14" stroke="var(--color-accent)" />
      <line x1="8" y1="18" x2="12" y2="18" stroke="var(--color-accent)" />
    </Svg>
  );
}

// ============================================================
// BRAND EMBLEM
// ============================================================

export function BrandEmblem({ size = 32, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <defs>
        <linearGradient id="emblemGradient" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stopColor="#1D4ED8" />
          <stop offset="50%" stopColor="#06B6D4" />
          <stop offset="100%" stopColor="#10B981" />
        </linearGradient>
      </defs>
      <path
        d="M6 4h12v2.5h-4.75v11H18V20H6v-2.5h4.75v-11H6V4Z"
        fill="url(#emblemGradient)"
        stroke="var(--color-accent)"
        strokeWidth="0.75"
      />
    </Svg>
  );
}

// ============================================================
// V3 — MATERIALS, COMPOSITE SECTIONS & PARAMETRIC STRUCTURES
// ============================================================

export function MaterialSteelIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polygon points="6,8 14,5 19,7.5 19,16 11,19 6,16.5" />
      <polyline points="6,8 11,10.5 19,7.5" stroke="var(--color-accent)" />
      <line x1="11" y1="10.5" x2="11" y2="19" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function MaterialStainlessIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="5" y="5" width="14" height="14" rx="1.5" />
      <line x1="8" y1="16" x2="16" y2="8" stroke="var(--color-accent)" />
      <line x1="8" y1="11.5" x2="11.5" y2="8" stroke="var(--color-accent)" />
      <line x1="12.5" y1="16" x2="16" y2="12.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function MaterialAluminiumIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="4.5" y="6" width="15" height="12" rx="1" />
      <circle cx="9" cy="12" r="2" stroke="var(--color-accent)" />
      <circle cx="15" cy="12" r="2" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function AxialTensionOnly({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="8.5" y1="12" x2="15.5" y2="12" />
      <line x1="4" y1="12" x2="8.5" y2="12" stroke="var(--color-accent)" />
      <polyline points="6.25,9.75 4,12 6.25,14.25" stroke="var(--color-accent)" />
      <line x1="15.5" y1="12" x2="20" y2="12" stroke="var(--color-accent)" />
      <polyline points="17.75,9.75 20,12 17.75,14.25" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function AxialCompressionOnly({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="12" y1="7" x2="12" y2="17" />
      <line x1="4" y1="12" x2="9.5" y2="12" stroke="var(--color-accent)" />
      <polyline points="7.25,9.75 9.5,12 7.25,14.25" stroke="var(--color-accent)" />
      <line x1="20" y1="12" x2="14.5" y2="12" stroke="var(--color-accent)" />
      <polyline points="16.75,9.75 14.5,12 16.75,14.25" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function CompositeWeldedI({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="5" y="4.5" width="14" height="2.25" />
      <rect x="5" y="17.25" width="14" height="2.25" />
      <rect x="10.75" y="6.75" width="2.5" height="10.5" />
      <circle cx="9.25" cy="8" r="0.8" fill="var(--color-accent)" stroke="var(--color-accent)" />
      <circle cx="14.75" cy="8" r="0.8" fill="var(--color-accent)" stroke="var(--color-accent)" />
      <circle cx="9.25" cy="16" r="0.8" fill="var(--color-accent)" stroke="var(--color-accent)" />
      <circle cx="14.75" cy="16" r="0.8" fill="var(--color-accent)" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function CompositeBoxGirder({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="5" y="5" width="14" height="14" rx="0.75" />
      <rect x="7.75" y="7.75" width="8.5" height="8.5" stroke="var(--color-accent)" />
      <line x1="5" y1="7.75" x2="19" y2="7.75" />
      <line x1="5" y1="16.25" x2="19" y2="16.25" />
    </Svg>
  );
}

export function CompositeDoubleChannel({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M4.5 5h5.5v2.25H7v9.5h3V19H4.5V5Z" />
      <path d="M19.5 5H14v2.25h3v9.5h-3V19h5.5V5Z" />
      <line x1="12" y1="6" x2="12" y2="18" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function CompositePlatedBeam({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M6.5 4.5h11v2.25h-4.25v8.5H17.5v2.25h-11v-2.25h4.25v-8.5H6.5V4.5Z" />
      <rect
        x="4.5"
        y="18.25"
        width="15"
        height="1.75"
        stroke="var(--color-accent)"
        fill="var(--color-accent)"
      />
    </Svg>
  );
}

export function CompositeCraneGirder({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M6 8.5h12v2h-4.75v7H18v2H6v-2h4.75v-7H6v-2Z" />
      <path d="M5 5.5h14v2.25H5V5.5Z" />
      <rect
        x="10.25"
        y="3.5"
        width="3.5"
        height="2"
        stroke="var(--color-accent)"
        fill="var(--color-accent)"
      />
    </Svg>
  );
}

export function PrattTrussIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="7.5" x2="20" y2="7.5" />
      <line x1="4" y1="16.5" x2="20" y2="16.5" />
      <line x1="4" y1="7.5" x2="4" y2="16.5" />
      <line x1="9.3" y1="7.5" x2="9.3" y2="16.5" />
      <line x1="14.7" y1="7.5" x2="14.7" y2="16.5" />
      <line x1="20" y1="7.5" x2="20" y2="16.5" />
      <line x1="4" y1="7.5" x2="9.3" y2="16.5" stroke="var(--color-accent)" />
      <line x1="9.3" y1="7.5" x2="14.7" y2="16.5" stroke="var(--color-accent)" />
      <line x1="20" y1="7.5" x2="14.7" y2="16.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function HoweTrussIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="7.5" x2="20" y2="7.5" />
      <line x1="4" y1="16.5" x2="20" y2="16.5" />
      <line x1="4" y1="7.5" x2="4" y2="16.5" />
      <line x1="9.3" y1="7.5" x2="9.3" y2="16.5" />
      <line x1="14.7" y1="7.5" x2="14.7" y2="16.5" />
      <line x1="20" y1="7.5" x2="20" y2="16.5" />
      <line x1="4" y1="16.5" x2="9.3" y2="7.5" stroke="var(--color-accent)" />
      <line x1="9.3" y1="16.5" x2="14.7" y2="7.5" stroke="var(--color-accent)" />
      <line x1="20" y1="16.5" x2="14.7" y2="7.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function PolonceauTrussIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polyline points="4,15.5 12,6.5 20,15.5" />
      <polyline points="4,15.5 12,12.5 20,15.5" stroke="var(--color-accent)" />
      <line x1="8" y1="11" x2="9.5" y2="13.5" stroke="var(--color-accent)" />
      <line x1="16" y1="11" x2="14.5" y2="13.5" stroke="var(--color-accent)" />
      <line x1="12" y1="6.5" x2="12" y2="12.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function LatticeTowerIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polyline points="6.5,19.5 9.5,4.5 14.5,4.5 17.5,19.5" />
      <line x1="8.5" y1="9.5" x2="15.5" y2="9.5" />
      <line x1="7.5" y1="14.5" x2="16.5" y2="14.5" />
      <line x1="8.5" y1="9.5" x2="16.5" y2="14.5" stroke="var(--color-accent)" />
      <line x1="15.5" y1="9.5" x2="7.5" y2="14.5" stroke="var(--color-accent)" />
      <line x1="4.5" y1="19.5" x2="19.5" y2="19.5" />
    </Svg>
  );
}

export function MonopitchPortalIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polyline points="5.5,18.5 5.5,9.5 18.5,5.5 18.5,18.5" stroke="var(--color-accent)" />
      <circle cx="5.5" cy="9.5" r="1.25" fill="currentColor" />
      <circle cx="18.5" cy="5.5" r="1.25" fill="currentColor" />
      <line x1="3.5" y1="18.5" x2="7.5" y2="18.5" />
      <line x1="16.5" y1="18.5" x2="20.5" y2="18.5" />
    </Svg>
  );
}

export function BracingXIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="5" y="5" width="14" height="14" rx="0.5" />
      <line x1="5" y1="5" x2="19" y2="19" stroke="var(--color-accent)" />
      <line x1="19" y1="5" x2="5" y2="19" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function BracingKIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="5" y="5" width="14" height="14" rx="0.5" />
      <polyline points="5,5 12,12 5,19" stroke="var(--color-accent)" />
      <line x1="12" y1="12" x2="19" y2="12" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function ExecutionClassIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="5.5" y="5" width="13" height="14" rx="1" />
      <polyline points="8.75,12.25 11,14.5 15.5,9.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function CorrosivityClassIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M12 4.5L18.5 7v5c0 4-2.75 6.75-6.5 7.75C8.25 18.75 5.5 16 5.5 12V7L12 4.5Z" />
      <path
        d="M12 9c1.5 2 2.25 3 2.25 4a2.25 2.25 0 1 1-4.5 0c0-1 .75-2 2.25-4Z"
        stroke="var(--color-accent)"
      />
    </Svg>
  );
}

export function TerrainSeaIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M4 15.5c2-1.5 4-1.5 6 0s4 1.5 6 0 3-1 4-0.5" stroke="var(--color-accent)" />
      <path d="M4 18.5c2-1.5 4-1.5 6 0s4 1.5 6 0 3-1 4-0.5" />
      <line x1="5" y1="8.5" x2="16" y2="8.5" stroke="var(--color-accent)" />
      <polyline points="13.75,6.25 16,8.5 13.75,10.75" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function TerrainOpenIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="17.5" x2="20" y2="17.5" />
      <circle cx="15.5" cy="11.5" r="2.75" stroke="var(--color-accent)" />
      <line x1="15.5" y1="14.25" x2="15.5" y2="17.5" />
      <line x1="5" y1="9.5" x2="10.5" y2="9.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function TerrainSuburbanIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="3.5" y1="18.5" x2="20.5" y2="18.5" />
      <polyline points="5,18.5 5,13 8.5,10.5 12,13 12,18.5" />
      <polyline
        points="13.5,18.5 13.5,11.5 16.5,9.5 19.5,11.5 19.5,18.5"
        stroke="var(--color-accent)"
      />
    </Svg>
  );
}

export function TerrainUrbanIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="3.5" y1="19" x2="20.5" y2="19" />
      <rect x="5" y="9" width="4.5" height="10" />
      <rect x="10.5" y="5" width="4.5" height="14" stroke="var(--color-accent)" />
      <rect x="16" y="11.5" width="3.5" height="7.5" />
    </Svg>
  );
}

export function SnowUndriftedIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polyline points="4.5,16.5 12,10.5 19.5,16.5" />
      <polyline points="4.5,13 12,7 19.5,13" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function SnowDriftedIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polyline points="4.5,16.5 12,10.5 19.5,16.5" />
      <polyline points="4.5,14.5 12,9 19.5,11" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function ActionFireIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4.5" y1="6" x2="19.5" y2="6" />
      <path
        d="M12 9c2.5 2.5 3.75 4.25 3.75 6.25a3.75 3.75 0 1 1-7.5 0c0-1.25.6-2.5 1.75-3.75.2 1.1.9 1.6 1.5 1.6-.25-1.4.1-2.8.5-4.1Z"
        stroke="var(--color-accent)"
      />
    </Svg>
  );
}

export function SoilProfileIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="5" y="5" width="14" height="14" rx="1" />
      <line x1="5" y1="9.5" x2="19" y2="9.5" stroke="var(--color-accent)" />
      <line x1="5" y1="14" x2="19" y2="14" strokeDasharray="2 2" />
    </Svg>
  );
}

export function SeismicSpectrumIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polyline points="5,5 5,19 19.5,19" />
      <path d="M5 15.5L8.5 8.5H12.5C14.5 13.5 16.5 16 19.5 17" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function TimeHistoryWaveIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="12" x2="20" y2="12" stroke="#64748B" strokeDasharray="2 2" />
      <polyline
        points="4,12 6.5,12 8,8.5 9.5,16.5 11.25,5.5 13,18.5 14.75,8 16.25,14.5 17.75,11 20,12"
        stroke="var(--color-accent)"
      />
    </Svg>
  );
}

export function FemHolePlateIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="4.5" y="6" width="15" height="12" rx="1" />
      <circle cx="12" cy="12" r="3" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function VonMisesStressIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4.5" y1="12" x2="19.5" y2="12" stroke="#64748B" strokeDasharray="2 2" />
      <line x1="12" y1="4.5" x2="12" y2="19.5" stroke="#64748B" strokeDasharray="2 2" />
      <ellipse
        cx="12"
        cy="12"
        rx="4.25"
        ry="7.25"
        transform="rotate(35 12 12)"
        stroke="var(--color-accent)"
      />
    </Svg>
  );
}

export function StripFootingIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="9.5" y="5" width="5" height="9" />
      <rect x="4.5" y="14" width="15" height="3.5" stroke="var(--color-accent)" />
      <line x1="3.5" y1="19.5" x2="20.5" y2="19.5" strokeDasharray="2 2" />
    </Svg>
  );
}

export function SteppedBlockIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="10" y="4.5" width="4" height="5.5" />
      <rect x="7.5" y="10" width="9" height="4" />
      <rect x="4.5" y="14" width="15" height="4" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function PileFoundationIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="4.5" y="5.5" width="15" height="3.5" />
      <rect x="7" y="9" width="2.5" height="10" stroke="var(--color-accent)" />
      <rect x="14.5" y="9" width="2.5" height="10" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function WinklerSpringIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4.5" y1="6.5" x2="19.5" y2="6.5" />
      <polyline points="7.5,6.5 6.25,9 8.75,11.5 6.25,14 7.5,16.5" stroke="var(--color-accent)" />
      <polyline points="12,6.5 10.75,9 13.25,11.5 10.75,14 12,16.5" stroke="var(--color-accent)" />
      <polyline
        points="16.5,6.5 15.25,9 17.75,11.5 15.25,14 16.5,16.5"
        stroke="var(--color-accent)"
      />
      <line x1="4.5" y1="18.5" x2="19.5" y2="18.5" />
    </Svg>
  );
}

export function NonlinearSpringIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polyline points="5,18 11,9.5 19,9.5" stroke="var(--color-accent)" />
      <line x1="4.5" y1="18" x2="19.5" y2="18" />
      <line x1="5" y1="5" x2="5" y2="19" />
    </Svg>
  );
}

export function PlasticHingeIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4.5" y1="12" x2="9" y2="12" />
      <line x1="15" y1="12" x2="19.5" y2="12" />
      <circle cx="12" cy="12" r="3" stroke="var(--color-accent)" />
      <circle cx="12" cy="12" r="1" fill="var(--color-accent)" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function BucklingModeIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="12" y1="5" x2="12" y2="19" strokeDasharray="2 2" />
      <path d="M12 5C15.5 9.5 15.5 14.5 12 19" stroke="var(--color-accent)" />
      <line x1="12" y1="4.5" x2="12" y2="7.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function LateralBucklingIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="7" y="4.5" width="10" height="2" />
      <rect x="7" y="17.5" width="10" height="2" />
      <rect x="11" y="6.5" width="2" height="11" />
      <path d="M15 6L18 9M18 9H15.5M18 9V6.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function ShearDiagramIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4.5" y1="7" x2="19.5" y2="7" />
      <path d="M5.5 7V15.5C9.5 15.5 14.5 13 18.5 7" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function MomentDiagramIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4.5" y1="7" x2="19.5" y2="7" />
      <path d="M5.5 7Q12 18.5 18.5 7" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function DimensionLinearIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="5.5" y1="7" x2="5.5" y2="17" />
      <line x1="18.5" y1="7" x2="18.5" y2="17" />
      <line x1="5.5" y1="12" x2="18.5" y2="12" stroke="var(--color-accent)" />
      <polyline points="8,9.75 5.5,12 8,14.25" stroke="var(--color-accent)" />
      <polyline points="16,9.75 18.5,12 16,14.25" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function CalcNotePdfIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <path d="M6 4.5H14.5L18 8V19.5H6V4.5Z" />
      <line x1="8.5" y1="11" x2="15.5" y2="11" />
      <line x1="8.5" y1="14.5" x2="13" y2="14.5" />
      <polyline points="13.5,16 14.75,17.25 17,14.75" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function ShearLugIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="4.5" y="13.5" width="15" height="5" />
      <rect x="5.5" y="9" width="13" height="2" />
      <rect
        x="10.5"
        y="11"
        width="3"
        height="4.5"
        stroke="var(--color-accent)"
        fill="var(--color-accent)"
      />
    </Svg>
  );
}

export function AnchorBoltIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4.5" y1="9.5" x2="19.5" y2="9.5" />
      <rect x="9.5" y="6" width="5" height="2" />
      <path d="M12 4.5v13.5h3.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function WeldFilletIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polyline points="6,5 6,18 19,18" />
      <polygon
        points="6,11.5 6,18 12.5,18"
        stroke="var(--color-accent)"
        fill="var(--color-accent)"
      />
    </Svg>
  );
}

export function BasePlateIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <rect x="9.5" y="4.5" width="5" height="10" />
      <rect x="4.5" y="14.5" width="15" height="2.25" stroke="var(--color-accent)" />
      <line x1="7" y1="13" x2="7" y2="18.5" stroke="var(--color-accent)" />
      <line x1="17" y1="13" x2="17" y2="18.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function GussetPlateIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="5" y1="5" x2="5" y2="19" />
      <line x1="5" y1="19" x2="19" y2="19" />
      <polygon points="5,10.5 5,19 13.5,19" stroke="var(--color-accent)" />
      <line x1="9" y1="15" x2="18" y2="6" />
    </Svg>
  );
}

export function HaunchBeamIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <polyline points="5.5,19 5.5,6.5 19.5,6.5" />
      <polygon points="5.5,9 13.5,9 5.5,14.5" stroke="var(--color-accent)" />
      <line x1="5.5" y1="9" x2="19.5" y2="9" />
    </Svg>
  );
}

export function CraneWheelLoadIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="16.5" x2="20" y2="16.5" />
      <circle cx="12" cy="12.5" r="3.5" />
      <line x1="12" y1="4.5" x2="12" y2="9" stroke="var(--color-accent)" />
      <polyline points="9.75,7 12,9.25 14.25,7" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function Eigenmode2Icon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4" y1="12" x2="20" y2="12" stroke="#64748B" strokeDasharray="2 2" />
      <path d="M4 12Q8 5.5 12 12T20 12" stroke="var(--color-accent)" />
      <circle cx="12" cy="12" r="1.25" fill="currentColor" />
    </Svg>
  );
}

export function ContactGapIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <line x1="4.5" y1="9.5" x2="19.5" y2="9.5" />
      <line x1="4.5" y1="14.5" x2="19.5" y2="14.5" />
      <polyline points="9.75,6.5 12,8.75 14.25,6.5" stroke="var(--color-accent)" />
      <polyline points="9.75,17.5 12,15.25 14.25,17.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

export function EurocodeCheckIcon({ size = 22, ...props }: IconProps) {
  return (
    <Svg size={size} {...props}>
      <circle cx="12" cy="12" r="7.5" />
      <polyline points="8.75,12.25 11,14.5 15.5,9.5" stroke="var(--color-accent)" />
    </Svg>
  );
}

// ============================================================
// ICON REGISTRY (for dynamic access)
// ============================================================

export const engineeringIcons = {
  // Sections
  ProfileIpe,
  ProfileHea,
  ProfileUpn,
  ProfileChs,
  ProfileRhs,
  ProfileAngle,
  // Supports
  SupportFixed,
  SupportPinned,
  SupportRoller,
  SupportSlider,
  SupportSpring,
  ReleaseHinge,
  SupportReaction,
  // Loads
  NodalPointLoad,
  UniformBeamLoad,
  TrapezoidalLoad,
  SpanPointLoad,
  TorqueMoment,
  SelfWeightGravity,
  DynamicAcceleration,
  ThermalLoadIcon,
  // CAD & EC3
  LocalAxes,
  MagneticSnap,
  MergeNodes,
  SectionCut,
  FlexuralBuckling,
  LateralTorsionalBuckling,
  DeflectionLimit,
  ModalVibration,
  LoadCombination,
  RollAngle,
  // V2
  BeamSegment,
  NodePin,
  PortalFrameIcon,
  WarrenTrussIcon,
  ContinuousBeamIcon,
  WindLoadIcon,
  SnowLoadIcon,
  MassWeightIcon,
  ConcreteBeamIcon,
  TimberBeamIcon,
  SteelJointIcon,
  SurfaceSlab,
  SurfacePressure,
  VolumetricMesh,
  WireframeMesh,
  // Workflow
  IconPlay,
  IconPlus,
  IconTrash,
  IconFrame,
  IconSupport,
  IconLoad,
  IconResults,
  IconReport,
  // V3
  MaterialSteelIcon,
  MaterialStainlessIcon,
  MaterialAluminiumIcon,
  AxialTensionOnly,
  AxialCompressionOnly,
  CompositeWeldedI,
  CompositeBoxGirder,
  CompositeDoubleChannel,
  CompositePlatedBeam,
  CompositeCraneGirder,
  PrattTrussIcon,
  HoweTrussIcon,
  PolonceauTrussIcon,
  LatticeTowerIcon,
  MonopitchPortalIcon,
  BracingXIcon,
  BracingKIcon,
  ExecutionClassIcon,
  CorrosivityClassIcon,
  TerrainSeaIcon,
  TerrainOpenIcon,
  TerrainSuburbanIcon,
  TerrainUrbanIcon,
  SnowUndriftedIcon,
  SnowDriftedIcon,
  ActionFireIcon,
  SoilProfileIcon,
  SeismicSpectrumIcon,
  TimeHistoryWaveIcon,
  FemHolePlateIcon,
  VonMisesStressIcon,
  StripFootingIcon,
  SteppedBlockIcon,
  PileFoundationIcon,
  WinklerSpringIcon,
  NonlinearSpringIcon,
  PlasticHingeIcon,
  BucklingModeIcon,
  LateralBucklingIcon,
  ShearDiagramIcon,
  MomentDiagramIcon,
  DimensionLinearIcon,
  CalcNotePdfIcon,
  ShearLugIcon,
  AnchorBoltIcon,
  WeldFilletIcon,
  BasePlateIcon,
  GussetPlateIcon,
  HaunchBeamIcon,
  CraneWheelLoadIcon,
  Eigenmode2Icon,
  ContactGapIcon,
  EurocodeCheckIcon,
  // Brand
  BrandEmblem,
} as const;

export type EngineeringIconName = keyof typeof engineeringIcons;
