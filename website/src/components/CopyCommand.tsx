import React, { useEffect, useRef, useState } from 'react';
import clsx from 'clsx';
import styles from './CopyCommand.module.css';

interface CopyCommandProps {
  command: string;
  className?: string;
}

export function CopyCommand({ command, className }: CopyCommandProps) {
  const [copied, setCopied] = useState(false);
  const timerRef = useRef<number | undefined>(undefined);

  useEffect(() => () => {
    window.clearTimeout(timerRef.current);
  }, []);

  const handleCopy = async () => {
    await navigator.clipboard.writeText(command);
    setCopied(true);
    window.clearTimeout(timerRef.current);
    timerRef.current = window.setTimeout(() => setCopied(false), 2000);
  };

  return (
    <button
      className={clsx(styles.copyCommand, className)}
      onClick={handleCopy}
      aria-label={`Copy command: ${command}`}
      data-testid="copy-command"
    >
      <code>{command}</code>
      <span className={styles.feedback}>{copied ? 'Copied!' : 'Copy'}</span>
    </button>
  );
}
