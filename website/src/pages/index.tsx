import React from 'react';
import useDocusaurusContext from '@docusaurus/useDocusaurusContext';
import Layout from '@theme/Layout';
import { Terminal } from '../components/Terminal';
import { EcosystemDiagram } from '../components/EcosystemDiagram';
import { ProductCard } from '../components/ProductCard';
import { CommandTabs } from '../components/CommandTabs';
import { CopyCommand } from '../components/CopyCommand';
import { Reveal } from '../components/Reveal';
import { copy } from '../data/copy';
import styles from './index.module.css';

export default function Home() {
  const { i18n } = useDocusaurusContext();
  const t = copy[i18n.currentLocale as keyof typeof copy] || copy.en;

  return (
    <Layout title={t.hero.title} description={t.hero.subtitle}>
      <main className={styles.main}>
        {/* Hero Section */}
        <section className={`${styles.hero} gradient-glow grid-pattern`}>
          <div className={styles.heroContent}>
            <div className={styles.heroLeft}>
              <div className={styles.kicker}>{t.hero.kicker}</div>
              <h1 className={styles.title}>{t.hero.title}</h1>
              <p className={styles.subtitle}>{t.hero.subtitle}</p>
              <div className={styles.heroActions}>
                <CopyCommand command={t.hero.installCommand} />
                <div className={styles.heroButtons}>
                  <a href="/docs/switch/intro" className={styles.button}>
                    {t.hero.cta.docs}
                  </a>
                  <a
                    href="https://github.com/byx-darwin/token-fleet-switch"
                    className={`${styles.button} ${styles.buttonSecondary}`}
                  >
                    {t.hero.cta.github}
                  </a>
                </div>
              </div>
            </div>
            <div className={styles.heroRight}>
              <Terminal
                lines={['tokenfleet switch start', 'tokenless compress', 'tokenfleet doctor']}
                typingSpeed={40}
              />
              <EcosystemDiagram />
            </div>
          </div>
        </section>

        {/* Product Matrix */}
        <section className={styles.products}>
          <Reveal>
            <h2 className={styles.sectionTitle}>{t.products.title}</h2>
            <p className={styles.sectionSubtitle}>{t.products.subtitle}</p>
          </Reveal>
          <div className={styles.productGrid}>
            <Reveal delay={100}>
              <ProductCard
                name={t.products.switch.name}
                description={t.products.switch.description}
                features={t.products.switch.features}
                icon={<span>🎛️</span>}
                link="/docs/switch/intro"
              />
            </Reveal>
            <Reveal delay={200}>
              <ProductCard
                name={t.products.tokenless.name}
                description={t.products.tokenless.description}
                features={t.products.tokenless.features}
                icon={<span>⚡</span>}
                link="/docs/tokenless/intro"
              />
            </Reveal>
            <Reveal delay={300}>
              <ProductCard
                name={t.products.llmBridge.name}
                description={t.products.llmBridge.description}
                features={t.products.llmBridge.features}
                icon={<span>🔌</span>}
                link="/docs/llm-bridge/intro"
              />
            </Reveal>
          </div>
        </section>

        {/* Features Grid */}
        <section className={styles.features}>
          <Reveal>
            <h2 className={styles.sectionTitle}>{t.features.title}</h2>
          </Reveal>
          <div className={styles.featureGrid}>
            <Reveal delay={100} className={styles.featureLarge}>
              <h3>{t.features.failover.title}</h3>
              <p>{t.features.failover.description}</p>
            </Reveal>
            <Reveal delay={200} className={styles.featureSmall}>
              <h3>{t.features.costTracking.title}</h3>
              <p>{t.features.costTracking.description}</p>
            </Reveal>
            <Reveal delay={300} className={styles.featureSmall}>
              <h3>{t.features.agentConfig.title}</h3>
              <p>{t.features.agentConfig.description}</p>
            </Reveal>
            <Reveal delay={400} className={styles.featureSmall}>
              <h3>{t.features.protocolTranslation.title}</h3>
              <p>{t.features.protocolTranslation.description}</p>
            </Reveal>
          </div>
        </section>

        {/* Stats Marquee */}
        <section className={styles.stats}>
          <div className={styles.statsMarquee}>
            <div className={styles.statsTrack}>
              <span>{t.stats.tokenSavings}</span>
              <span>•</span>
              <span>{t.stats.agentSupport}</span>
              <span>•</span>
              <span>{t.stats.tests}</span>
              <span>•</span>
              <span>{t.stats.license}</span>
              <span>•</span>
              <span>{t.stats.tokenSavings}</span>
              <span>•</span>
              <span>{t.stats.agentSupport}</span>
              <span>•</span>
              <span>{t.stats.tests}</span>
              <span>•</span>
              <span>{t.stats.license}</span>
            </div>
          </div>
        </section>

        {/* Quick Start Tabs */}
        <section className={styles.quickStart}>
          <Reveal>
            <h2 className={styles.sectionTitle}>{t.quickStart.title}</h2>
            <CommandTabs tabs={t.quickStart.tabs} />
          </Reveal>
        </section>

        {/* Install CTA */}
        <section className={styles.install}>
          <Reveal>
            <h2 className={styles.installTitle}>{t.install.title}</h2>
            <p className={styles.installSubtitle}>{t.install.subtitle}</p>
            <CopyCommand command={t.install.command} className={styles.installCommand} />
          </Reveal>
        </section>
      </main>
    </Layout>
  );
}
