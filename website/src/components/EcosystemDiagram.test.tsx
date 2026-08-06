import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/react';
import { EcosystemDiagram } from './EcosystemDiagram';

describe('EcosystemDiagram', () => {
  it('renders ecosystem diagram', () => {
    const { container } = render(<EcosystemDiagram />);
    expect(container.querySelector('svg')).toBeInTheDocument();
  });

  it('exposes an accessible name via role=img', () => {
    render(<EcosystemDiagram />);
    expect(screen.getByRole('img', { name: 'TokenFleet ecosystem diagram' })).toBeInTheDocument();
  });
});
