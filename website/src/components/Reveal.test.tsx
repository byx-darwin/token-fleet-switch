import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/react';
import { Reveal } from './Reveal';

describe('Reveal', () => {
  it('renders children', () => {
    render(
      <Reveal>
        <div>Test content</div>
      </Reveal>
    );
    expect(screen.getByText('Test content')).toBeInTheDocument();
  });
});
