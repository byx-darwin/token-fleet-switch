import { describe, it, expect } from 'vitest';
import { render } from '@testing-library/react';
import { EcosystemDiagram } from './EcosystemDiagram';

describe('EcosystemDiagram', () => {
  it('renders ecosystem diagram', () => {
    const { container } = render(<EcosystemDiagram />);
    expect(container.querySelector('svg')).toBeInTheDocument();
  });
});
