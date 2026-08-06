import React, { useState } from 'react';
import clsx from 'clsx';
import styles from './CopyCommand.module.css';

interface CopyCommandProps {
  command: string;
  className?: string;
}

export function CopyCommand({ command, className }: CopyCommandProps) {
  const [copied, setCopied] = useState(false);

  const handleCopy = async () => {
    await navigator.clipboard.writeText(command);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };

  return (
    <button
      className={clsx(styles.copyCommand, className)}
      onClick={handleCopy}
      aria-label={`Copy command: ${command}`}
    >
      <code>{command}</code>
      <span className={styles.feedback}>{copied ? 'Copied!' : 'Copy'}</span>
    </button>
  );
}
