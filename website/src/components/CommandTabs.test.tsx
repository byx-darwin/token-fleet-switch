import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/react';
import { CommandTabs } from './CommandTabs';

describe('CommandTabs', () => {
  it('renders command tabs', () => {
    render(
      <CommandTabs
        tabs={[
          { label: 'Tab 1', command: 'cmd1', output: 'output1' },
          { label: 'Tab 2', command: 'cmd2', output: 'output2' },
        ]}
      />
    );
    expect(screen.getByText('Tab 1')).toBeInTheDocument();
    expect(screen.getByText('cmd1')).toBeInTheDocument();
  });
});
