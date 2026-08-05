import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/react';
import { ProductCard } from './ProductCard';

describe('ProductCard', () => {
  it('renders product card', () => {
    render(
      <ProductCard
        name="Test Product"
        description="Test description"
        features={['Feature 1', 'Feature 2']}
        icon={<div>Icon</div>}
        link="/test"
      />
    );
    expect(screen.getByText('Test Product')).toBeInTheDocument();
  });
});
