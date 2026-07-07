interface FlowArrowProps {
  /** Whether the flowing dot animation is active */
  animated: boolean;
}

const dotStyle = `
@keyframes flow-dot {
  0% { offset-distance: 0%; }
  100% { offset-distance: 100%; }
}
`;

export function FlowArrow({ animated }: FlowArrowProps): React.JSX.Element {
  const pathId = `flow-path-${Math.random().toString(36).slice(2, 8)}`;

  return (
    <div className="flex items-center px-1 text-muted-foreground">
      <style>{dotStyle}</style>
      <svg width="60" height="24" viewBox="0 0 60 24" className="overflow-visible">
        <defs>
          <marker
            id={`arrowhead-${pathId}`}
            markerWidth="6"
            markerHeight="4"
            refX="5"
            refY="2"
            orient="auto"
          >
            <polygon points="0 0, 6 2, 0 4" fill="currentColor" />
          </marker>
        </defs>
        <path
          id={pathId}
          d="M 0 12 L 50 12"
          stroke="currentColor"
          strokeWidth="1.5"
          fill="none"
          markerEnd={`url(#arrowhead-${pathId})`}
        />
        {animated && (
          <g className="text-brand-400">
            <circle
              r="3"
              fill="currentColor"
              style={{
                offsetPath: `path('M 0 12 L 50 12')`,
                animation: "flow-dot 2s linear infinite",
              }}
            />
          </g>
        )}
      </svg>
    </div>
  );
}
