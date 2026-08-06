import React from 'react';
import clsx from 'clsx';
import styles from './ProductCard.module.css';

interface ProductCardProps {
  name: string;
  description: string;
  features: string[];
  icon: React.ReactNode;
  link: string;
  className?: string;
}

export function ProductCard({ name, description, features, icon, link, className }: ProductCardProps) {
  return (
    <a href={link} className={clsx(styles.productCard, className)} data-testid="product-card">
      <div className={styles.icon}>{icon}</div>
      <h3 className={styles.title}>{name}</h3>
      <p className={styles.description}>{description}</p>
      <ul className={styles.features}>
        {features.map((feature, index) => (
          <li key={index}>{feature}</li>
        ))}
      </ul>
      <span className={styles.link}>Learn more →</span>
    </a>
  );
}
