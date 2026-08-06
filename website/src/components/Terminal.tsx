import React, { useEffect, useState } from 'react';
import clsx from 'clsx';
import styles from './Terminal.module.css';

interface TerminalProps {
  lines: string[];
  typingSpeed?: number;
  className?: string;
}

export function Terminal({ lines, typingSpeed = 50, className }: TerminalProps) {
  const [displayedLines, setDisplayedLines] = useState<string[]>([]);
  const [currentLineIndex, setCurrentLineIndex] = useState(0);
  const [currentCharIndex, setCurrentCharIndex] = useState(0);

  useEffect(() => {
    if (currentLineIndex >= lines.length) return;

    const currentLine = lines[currentLineIndex];

    if (currentCharIndex < currentLine.length) {
      const timeout = setTimeout(() => {
        setDisplayedLines(prev => {
          const newLines = [...prev];
          newLines[currentLineIndex] = currentLine.slice(0, currentCharIndex + 1);
          return newLines;
        });
        setCurrentCharIndex(prev => prev + 1);
      }, typingSpeed);

      return () => clearTimeout(timeout);
    } else {
      const timeout = setTimeout(() => {
        setCurrentLineIndex(prev => prev + 1);
        setCurrentCharIndex(0);
        setDisplayedLines(prev => [...prev, '']);
      }, 500);

      return () => clearTimeout(timeout);
    }
  }, [currentLineIndex, currentCharIndex, lines, typingSpeed]);

  return (
    <div className={clsx(styles.terminal, className)} data-testid="terminal">
      <div className={styles.terminalHeader}>
        <div className={styles.terminalDot} style={{ background: '#EF4444' }} />
        <div className={styles.terminalDot} style={{ background: '#F59E0B' }} />
        <div className={styles.terminalDot} style={{ background: '#10B981' }} />
      </div>
      <div className={styles.terminalBody}>
        {displayedLines.map((line, index) => (
          <div key={index} className={styles.terminalLine}>
            <span className={styles.terminalPrompt}>$</span>
            <span>{line}</span>
          </div>
        ))}
        {currentLineIndex < lines.length && (
          <div className={styles.terminalLine}>
            <span className={styles.terminalPrompt}>$</span>
            <span className={styles.cursor} />
          </div>
        )}
      </div>
    </div>
  );
}
