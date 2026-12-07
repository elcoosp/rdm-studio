import type { ReactElement } from "react";
import type { FeatureId } from "./feature";

export function DeliverablePreviewSvg({ feature }: { feature: FeatureId }): ReactElement {
  return (
    <div
      className="relative flex h-[152px] w-full shrink-0 items-center justify-center overflow-hidden rounded-md border border-hairline bg-canvas p-2 sm:w-[220px]"
      aria-hidden="true"
    >
      <style>{`
        @keyframes rdmDashFlow { to { stroke-dashoffset: -24; } }
        @keyframes rdmPulseRing {
          0%, 100% { opacity: 0.25; transform: scale(0.95); }
          50% { opacity: 0.65; transform: scale(1.05); }
        }
        @keyframes rdmFloatNode {
          0%, 100% { transform: translateY(0px); }
          50% { transform: translateY(-2.5px); }
        }
        @keyframes rdmWaveSway {
          0%, 100% { transform: translateX(0px); }
          50% { transform: translateX(3px); }
        }
        @media (prefers-reduced-motion: reduce) {
          .rdm-anim-dash, .rdm-anim-pulse, .rdm-anim-float, .rdm-anim-sway { animation: none !important; }
        }
        .rdm-anim-dash { animation: rdmDashFlow 1.8s linear infinite; }
        .rdm-anim-pulse { transform-origin: center; transform-box: fill-box; animation: rdmPulseRing 2.4s ease-in-out infinite; }
        .rdm-anim-float { animation: rdmFloatNode 2.8s ease-in-out infinite; }
        .rdm-anim-sway { animation: rdmWaveSway 2.2s ease-in-out infinite; }
      `}</style>

      {feature === "bim_interop_pro" && (
        <svg viewBox="0 0 200 130" className="h-full w-full">
          <path
            d="M26 98 L62 80 L118 80 L82 98 Z"
            stroke="#94A3B8"
            strokeWidth="1"
            strokeDasharray="3 3"
            fill="none"
          />
          <g stroke="#0F172A" strokeWidth="1.8" fill="none" strokeLinejoin="round">
            <path d="M34 94 V46 L68 32 L102 46 V94" />
            <path d="M62 80 V34 L96 20 L130 34 V80" stroke="#475569" strokeWidth="1.4" />
            <line x1="34" y1="46" x2="62" y2="34" stroke="#1D4ED8" strokeWidth="1.6" />
            <line x1="68" y1="32" x2="96" y2="20" stroke="#1D4ED8" strokeWidth="1.6" />
            <line x1="102" y1="46" x2="130" y2="34" stroke="#1D4ED8" strokeWidth="1.6" />
          </g>
          <path
            d="M118 58 H148"
            stroke="#1D4ED8"
            strokeWidth="1.75"
            strokeDasharray="4 4"
            className="rdm-anim-dash"
          />
          <polygon points="147,54.5 153,58 147,61.5" fill="#1D4ED8" />
          <g className="rdm-anim-float">
            <rect
              x="155"
              y="26"
              width="38"
              height="24"
              rx="4"
              fill="#FFFFFF"
              stroke="#1D4ED8"
              strokeWidth="1.3"
            />
            <text
              x="174"
              y="41"
              textAnchor="middle"
              fontSize="9.5"
              fontWeight="700"
              fill="#1D4ED8"
              className="font-data"
            >
              IFC4
            </text>
          </g>
          <g className="rdm-anim-float" style={{ animationDelay: "0.7s" }}>
            <rect
              x="155"
              y="60"
              width="38"
              height="24"
              rx="4"
              fill="#FFFFFF"
              stroke="#0F172A"
              strokeWidth="1.2"
            />
            <text
              x="174"
              y="75"
              textAnchor="middle"
              fontSize="9.5"
              fontWeight="700"
              fill="#0F172A"
              className="font-data"
            >
              SAF
            </text>
          </g>
          <text
            x="100"
            y="118"
            textAnchor="middle"
            fontSize="8"
            fill="#64748B"
            className="font-data"
          >
            COORDINATION BIM BIDIRECTIONNELLE
          </text>
        </svg>
      )}

      {feature === "note_signable_export" && (
        <svg viewBox="0 0 200 130" className="h-full w-full">
          <rect
            x="30"
            y="10"
            width="88"
            height="110"
            rx="4"
            fill="#FFFFFF"
            stroke="#CBD5E1"
            strokeWidth="1.2"
          />
          <rect x="38" y="18" width="44" height="6" rx="1.5" fill="#0F172A" />
          <rect x="38" y="28" width="68" height="3.5" rx="1" fill="#94A3B8" />
          <line x1="40" y1="54" x2="108" y2="54" stroke="#94A3B8" strokeWidth="1" />
          <path
            d="M40 54 Q74 82 108 54"
            fill="rgba(29,78,216,0.12)"
            stroke="#1D4ED8"
            strokeWidth="1.75"
            strokeDasharray="4 3"
            className="rdm-anim-dash"
          />
          <rect x="38" y="88" width="52" height="3.5" rx="1" fill="#CBD5E1" />
          <rect x="38" y="96" width="38" height="3.5" rx="1" fill="#CBD5E1" />
          <circle cx="148" cy="62" r="24" fill="rgba(16,185,129,0.16)" className="rdm-anim-pulse" />
          <circle cx="148" cy="62" r="18" fill="#FFFFFF" stroke="#10B981" strokeWidth="1.6" />
          <polyline
            points="141,62.5 146,67.5 156,56.5"
            fill="none"
            stroke="#10B981"
            strokeWidth="2.2"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <text
            x="148"
            y="94"
            textAnchor="middle"
            fontSize="8"
            fontWeight="600"
            fill="#059669"
            className="font-data"
          >
            SHA-256 · PDF/A
          </text>
        </svg>
      )}

      {feature === "custom_firm_branding" && (
        <svg viewBox="0 0 200 130" className="h-full w-full">
          <rect
            x="18"
            y="14"
            width="164"
            height="102"
            rx="5"
            fill="#FFFFFF"
            stroke="#CBD5E1"
            strokeWidth="1.2"
          />
          <rect
            x="26"
            y="22"
            width="44"
            height="30"
            rx="3"
            fill="rgba(29,78,216,0.08)"
            stroke="#1D4ED8"
            strokeWidth="1.3"
            strokeDasharray="3 2"
            className="rdm-anim-dash"
          />
          <text
            x="48"
            y="40"
            textAnchor="middle"
            fontSize="8"
            fontWeight="700"
            fill="#1D4ED8"
            className="font-data"
          >
            LOGO BET
          </text>
          <rect x="78" y="24" width="92" height="6" rx="1.5" fill="#0F172A" />
          <rect x="78" y="34" width="64" height="4" rx="1" fill="#64748B" />
          <rect x="78" y="42" width="76" height="4" rx="1" fill="#94A3B8" />
          <line x1="26" y1="64" x2="174" y2="64" stroke="#E2E8F0" strokeWidth="1" />
          <rect x="26" y="72" width="70" height="34" rx="3" fill="#F8FAFC" stroke="#E2E8F0" />
          <text x="32" y="84" fontSize="7.5" fill="#64748B" className="font-data">
            INGÉNIEUR
          </text>
          <path
            d="M34 98 Q46 90 56 97 T84 94"
            fill="none"
            stroke="#1D4ED8"
            strokeWidth="1.5"
            strokeLinecap="round"
          />
          <rect
            x="104"
            y="72"
            width="70"
            height="34"
            rx="3"
            fill="#F8FAFC"
            stroke="#10B981"
            strokeWidth="1.1"
          />
          <text x="110" y="84" fontSize="7.5" fill="#059669" className="font-data">
            VISA VALIDÉ
          </text>
          <polyline
            points="154,93 158,97 165,89"
            fill="none"
            stroke="#10B981"
            strokeWidth="1.8"
            strokeLinecap="round"
          />
        </svg>
      )}

      {feature === "connections_ec3" && (
        <svg viewBox="0 0 200 130" className="h-full w-full">
          <rect
            x="24"
            y="42"
            width="44"
            height="44"
            fill="#E2E8F0"
            stroke="#475569"
            strokeWidth="1.2"
          />
          <rect
            x="68"
            y="24"
            width="46"
            height="80"
            rx="2"
            fill="rgba(29,78,216,0.08)"
            stroke="#0F172A"
            strokeWidth="1.5"
          />
          <polygon points="68,42 75,49 68,49" fill="#F59E0B" />
          <polygon points="68,86 75,79 68,79" fill="#F59E0B" />
          {[38, 64, 90].map((cy) =>
            [81, 101].map((cx) => (
              <g key={`${cx}-${cy}`}>
                <circle cx={cx} cy={cy} r="4.5" fill="#FFFFFF" stroke="#1D4ED8" strokeWidth="1.4" />
                <circle cx={cx} cy={cy} r="1.2" fill="#1D4ED8" />
              </g>
            )),
          )}
          <g className="rdm-anim-sway">
            <line x1="124" y1="64" x2="168" y2="64" stroke="#1D4ED8" strokeWidth="2" />
            <polygon points="167,60.5 174,64 167,67.5" fill="#1D4ED8" />
            <text
              x="146"
              y="55"
              textAnchor="middle"
              fontSize="8.5"
              fontWeight="600"
              fill="#1D4ED8"
              className="font-data"
            >
              N_Ed
            </text>
          </g>
          <line x1="91" y1="108" x2="91" y2="123" stroke="#DC2626" strokeWidth="2" />
          <polygon points="87.5,121 91,127 94.5,121" fill="#DC2626" />
          <text
            x="114"
            y="121"
            fontSize="8.5"
            fontWeight="600"
            fill="#DC2626"
            className="font-data"
          >
            V_Ed
          </text>
        </svg>
      )}

      {feature === "second_order_p_delta" && (
        <svg viewBox="0 0 200 130" className="h-full w-full">
          <polyline points="30,16 30,104 176,104" fill="none" stroke="#64748B" strokeWidth="1.2" />
          <line
            x1="30"
            y1="104"
            x2="156"
            y2="24"
            stroke="#94A3B8"
            strokeWidth="1.3"
            strokeDasharray="4 3"
          />
          <path
            d="M30 104 Q96 60 162 44"
            fill="none"
            stroke="#1D4ED8"
            strokeWidth="2.2"
            strokeDasharray="6 3"
            className="rdm-anim-dash"
          />
          <circle cx="116" cy="58" r="4" fill="#F59E0B" stroke="#FFFFFF" strokeWidth="1.2" />
          <circle cx="162" cy="44" r="4.5" fill="#DC2626" stroke="#FFFFFF" strokeWidth="1.2" />
          <text x="148" y="34" fontSize="8.5" fontWeight="700" fill="#DC2626" className="font-data">
            λ_cr
          </text>
          <text
            x="104"
            y="118"
            textAnchor="middle"
            fontSize="8"
            fill="#64748B"
            className="font-data"
          >
            [Ke + Kg(N)] · u = F
          </text>
        </svg>
      )}

      {feature === "dynamics_seismic_ec8" && (
        <svg viewBox="0 0 200 130" className="h-full w-full">
          <polyline points="24,18 24,96 180,96" fill="none" stroke="#64748B" strokeWidth="1.2" />
          <path
            d="M24 80 L44 36 H82 C104 62 134 78 176 86"
            fill="rgba(29,78,216,0.08)"
            stroke="#1D4ED8"
            strokeWidth="2"
          />
          <path
            d="M28 96 L46 84 L58 106 L70 76 L84 112 L96 82 L110 102 L124 90 L142 96"
            fill="none"
            stroke="#DC2626"
            strokeWidth="1.3"
            strokeDasharray="3 2"
            className="rdm-anim-dash"
          />
          <text
            x="100"
            y="121"
            textAnchor="middle"
            fontSize="8"
            fill="#64748B"
            className="font-data"
          >
            EN 1998-1 · CQC / SRSS · NEWMARK-β
          </text>
        </svg>
      )}

      {feature === "fire_design_ec3" && (
        <svg viewBox="0 0 200 130" className="h-full w-full">
          <path
            d="M74 26 H126 V36 H105 V84 H126 V94 H74 V84 H95 V36 H74 Z"
            fill="rgba(220,38,38,0.12)"
            stroke="#DC2626"
            strokeWidth="1.6"
          />
          <path
            d="M44 86 C40 72 52 64 48 50"
            fill="none"
            stroke="#F59E0B"
            strokeWidth="1.8"
            strokeLinecap="round"
            className="rdm-anim-float"
          />

          <path
            d="M156 86 C160 72 148 64 152 50"
            fill="none"
            stroke="#F59E0B"
            strokeWidth="1.8"
            strokeLinecap="round"
            className="rdm-anim-float"
          />
          <text
            x="100"
            y="116"
            textAnchor="middle"
            fontSize="8"
            fontWeight="600"
            fill="#DC2626"
            className="font-data"
          >
            ISO 834 · R30 → R120 (EC3-1-2)
          </text>
        </svg>
      )}
      {feature === "geotech_foundations_ec7" && (
        <svg viewBox="0 0 200 130" className="h-full w-full">
          <rect
            x="88"
            y="16"
            width="24"
            height="34"
            fill="#E2E8F0"
            stroke="#475569"
            strokeWidth="1.2"
          />
          <rect
            x="44"
            y="50"
            width="112"
            height="26"
            rx="2"
            fill="rgba(29,78,216,0.1)"
            stroke="#0F172A"
            strokeWidth="1.5"
          />
          <line x1="50" y1="70" x2="150" y2="70" stroke="#1D4ED8" strokeWidth="1.8" />
          <polygon
            points="44,82 156,82 156,102 44,94"
            fill="rgba(16,185,129,0.16)"
            stroke="#10B981"
            strokeWidth="1.3"
          />
          <text
            x="100"
            y="118"
            textAnchor="middle"
            fontSize="8"
            fill="#64748B"
            className="font-data"
          >
            PORTANCE EC7 & POINÇONNEMENT EC2
          </text>
        </svg>
      )}
      {feature === "section_optimizer" && (
        <svg viewBox="0 0 200 130" className="h-full w-full">
          <polyline points="32,18 32,102 174,102" fill="none" stroke="#64748B" strokeWidth="1.2" />
          <line
            x1="32"
            y1="42"
            x2="174"
            y2="42"
            stroke="#DC2626"
            strokeWidth="1.1"
            strokeDasharray="3 3"
          />
          <path d="M54 90 Q86 64 146 48" fill="none" stroke="#1D4ED8" strokeWidth="1.6" />
          <circle cx="146" cy="48" r="4" fill="#94A3B8" />
          <circle cx="106" cy="58" r="4" fill="#94A3B8" />
          <circle cx="76" cy="70" r="8" fill="rgba(16,185,129,0.25)" className="rdm-anim-pulse" />
          <circle cx="76" cy="70" r="4.5" fill="#10B981" stroke="#FFFFFF" strokeWidth="1.2" />
          <text
            x="100"
            y="118"
            textAnchor="middle"
            fontSize="8"
            fill="#64748B"
            className="font-data"
          >
            PARETO MASSE / TAUX η ≤ 1,00
          </text>
        </svg>
      )}
      {feature === "shared_firm_libraries" && (
        <svg viewBox="0 0 200 130" className="h-full w-full">
          <rect
            x="44"
            y="22"
            width="112"
            height="72"
            rx="6"
            fill="#FFFFFF"
            stroke="#1D4ED8"
            strokeWidth="1.4"
          />
          <rect x="56" y="34" width="48" height="7" rx="1.5" fill="#0F172A" />
          <rect x="56" y="46" width="88" height="5" rx="1" fill="#94A3B8" />
          <rect x="56" y="56" width="72" height="5" rx="1" fill="#CBD5E1" />
          <circle cx="140" cy="74" r="14" fill="rgba(29,78,216,0.14)" className="rdm-anim-pulse" />
          <rect x="133" y="72" width="14" height="11" rx="2" fill="#1D4ED8" />
          <path d="M136 72v-3a4 4 0 0 1 8 0v3" fill="none" stroke="#1D4ED8" strokeWidth="1.6" />
          <text
            x="100"
            y="114"
            textAnchor="middle"
            fontSize="8"
            fill="#64748B"
            className="font-data"
          >
            CATALOGUES & ANCRAGES CERTIFIÉS
          </text>
        </svg>
      )}
    </div>
  );
}
