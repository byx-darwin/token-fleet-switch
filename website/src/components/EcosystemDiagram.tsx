import React from 'react';
import styles from './EcosystemDiagram.module.css';

export function EcosystemDiagram() {
  return (
    <div className={styles.diagram}>
      <svg
        viewBox="0 0 400 300"
        className={styles.svg}
        role="img"
        aria-label="TokenFleet ecosystem diagram"
        data-testid="ecosystem-diagram"
      >
        {/* Connection lines */}
        <line x1="200" y1="150" x2="100" y2="80" className={styles.connection} aria-hidden="true" />
        <line x1="200" y1="150" x2="300" y2="80" className={styles.connection} aria-hidden="true" />
        <line x1="200" y1="150" x2="200" y2="250" className={styles.connection} aria-hidden="true" />

        {/* Switch - center */}
        <g className={styles.node}>
          <circle cx="200" cy="150" r="40" className={styles.nodeCircle} />
          <text x="200" y="155" textAnchor="middle" className={styles.nodeText}>
            Switch
          </text>
        </g>

        {/* Tokenless - top left */}
        <g className={styles.node}>
          <circle cx="100" cy="80" r="35" className={styles.nodeCircle} />
          <text x="100" y="85" textAnchor="middle" className={styles.nodeText}>
            Tokenless
          </text>
        </g>

        {/* llm-bridge - top right */}
        <g className={styles.node}>
          <circle cx="300" cy="80" r="35" className={styles.nodeCircle} />
          <text x="300" y="85" textAnchor="middle" className={styles.nodeText}>
            llm-bridge
          </text>
        </g>

        {/* Agents - bottom */}
        <g className={styles.node}>
          <circle cx="200" cy="250" r="30" className={styles.nodeCircle} />
          <text x="200" y="255" textAnchor="middle" className={styles.nodeText}>
            Agents
          </text>
        </g>
      </svg>
    </div>
  );
}
