import React, { useState } from 'react';
import clsx from 'clsx';
import styles from './CommandTabs.module.css';

interface Tab {
  label: string;
  command: string;
  output: string;
}

interface CommandTabsProps {
  tabs: Tab[];
  className?: string;
}

export function CommandTabs({ tabs, className }: CommandTabsProps) {
  const [activeTab, setActiveTab] = useState(0);

  return (
    <div className={clsx(styles.commandTabs, className)} data-testid="command-tabs">
      <div className={styles.tabList}>
        {tabs.map((tab, index) => (
          <button
            key={index}
            className={clsx(styles.tab, activeTab === index && styles.active)}
            onClick={() => setActiveTab(index)}
          >
            {tab.label}
          </button>
        ))}
      </div>
      <div className={styles.tabContent}>
        <div className={styles.command}>
          <span className={styles.prompt}>$</span>
          <code>{tabs[activeTab].command}</code>
        </div>
        <pre className={styles.output}>{tabs[activeTab].output}</pre>
      </div>
    </div>
  );
}
