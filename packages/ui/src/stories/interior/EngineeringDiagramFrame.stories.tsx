import { EngineeringDiagramFrame, SvgDimensionLine } from "../../interior/EngineeringDiagramFrame";

export default {
  title: "Interior/EngineeringDiagramFrame",
  component: EngineeringDiagramFrame,
  tags: ["autodocs"],
};

export const BeamDiagram = {
  render: () => (
    <EngineeringDiagramFrame title="Moment fléchissant" subtitle="ELU 101 · G+Q" minHeight={180}>
      <svg viewBox="0 0 100 40" className="w-full">
        <polyline
          points="0,10 50,35 100,10"
          fill="none"
          stroke="var(--svg-accent)"
          strokeWidth="1.5"
        />
        <SvgDimensionLine x1={10} y1={10} x2={90} y2={10} label="L = 4,00 m" />
      </svg>
    </EngineeringDiagramFrame>
  ),
};
