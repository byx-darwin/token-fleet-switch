import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/react';
import { Terminal } from './Terminal';

describe('Terminal', () => {
  it('renders terminal with lines', () => {
    render(<Terminal lines={['npm install', 'npm start']} />);
    expect(screen.getByText('$')).toBeInTheDocument();
  });
});
