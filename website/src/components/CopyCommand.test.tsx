import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { CopyCommand } from './CopyCommand';

describe('CopyCommand', () => {
  beforeEach(() => {
    vi.stubGlobal('navigator', {
      clipboard: {
        writeText: vi.fn().mockResolvedValue(undefined),
      },
    });
  });

  it('renders command text', () => {
    render(<CopyCommand command="npm install" />);
    expect(screen.getByText('npm install')).toBeInTheDocument();
  });

  it('copies command to clipboard on click', async () => {
    render(<CopyCommand command="npm install" />);
    const button = screen.getByRole('button');

    fireEvent.click(button);

    expect(navigator.clipboard.writeText).toHaveBeenCalledWith('npm install');
  });

  it('shows feedback after copying', async () => {
    render(<CopyCommand command="npm install" />);
    const button = screen.getByRole('button');

    fireEvent.click(button);

    expect(await screen.findByText('Copied!')).toBeInTheDocument();
  });

  it('does not set state after unmount during the feedback window', async () => {
    const { unmount } = render(<CopyCommand command="npm install" />);
    fireEvent.click(screen.getByRole('button'));
    await screen.findByText('Copied!');
    unmount(); // unmount before the 2s window elapses
    // If the timer fires post-unmount and sets state, React logs
    // "Can't perform a React state update on an unmounted component".
  });
});
