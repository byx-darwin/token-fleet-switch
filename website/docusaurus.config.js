// @ts-check

const algoliaConfigured =
  process.env.ALGOLIA_APP_ID && process.env.ALGOLIA_API_KEY && process.env.ALGOLIA_INDEX_NAME;

/** @type {import('@docusaurus/types').Config} */
const config = {
  title: 'TokenFleet',
  tagline: 'AI Coding Agent Operations Console',
  favicon: 'img/favicon.svg',

  url: 'https://tokenfleet-ai.github.io',
  baseUrl: '/token-fleet-switch/',

  organizationName: 'byx-darwin',
  projectName: 'token-fleet-switch',

  onBrokenLinks: 'throw',
  onBrokenMarkdownLinks: 'warn',

  i18n: {
    defaultLocale: 'en',
    locales: ['en', 'zh-CN'],
    localeConfigs: {
      en: { label: 'English', direction: 'ltr' },
      'zh-CN': { label: '简体中文', direction: 'ltr' },
    },
  },

  presets: [
    [
      'classic',
      /** @type {import('@docusaurus/preset-classic').Options} */
      ({
        docs: {
          sidebarPath: './sidebars.js',
          editUrl: 'https://github.com/byx-darwin/token-fleet-switch/tree/main/website/',
        },
        blog: {
          showReadingTime: true,
          postsPerPage: 5,
          blogSidebarCount: 'ALL',
        },
        theme: {
          customCss: './src/css/custom.css',
        },
      }),
    ],
  ],

  ...(algoliaConfigured ? { themes: ['@docusaurus/theme-search-algolia'] } : {}),

  themeConfig:
    /** @type {import('@docusaurus/preset-classic').ThemeConfig} */
    ({
      colorMode: {
        defaultMode: 'dark',
        disableSwitch: false,
        respectPrefersColorScheme: true,
      },
      navbar: {
        title: 'TokenFleet',
        logo: {
          alt: 'TokenFleet Logo',
          src: 'img/logo.svg',
        },
        items: [
          {
            type: 'docSidebar',
            sidebarId: 'switchSidebar',
            position: 'left',
            label: 'Switch',
          },
          {
            type: 'docSidebar',
            sidebarId: 'tokenlessSidebar',
            position: 'left',
            label: 'Tokenless',
          },
          {
            type: 'docSidebar',
            sidebarId: 'llmBridgeSidebar',
            position: 'left',
            label: 'llm-bridge',
          },
          {
            type: 'docSidebar',
            sidebarId: 'agentsSidebar',
            position: 'left',
            label: 'Agents',
          },
          {
            type: 'docSidebar',
            sidebarId: 'advancedSidebar',
            position: 'left',
            label: 'Advanced',
          },
          { to: '/blog', label: 'Blog', position: 'left' },
          {
            type: 'localeDropdown',
            position: 'right',
          },
          {
            href: 'https://github.com/byx-darwin/token-fleet-switch',
            label: 'GitHub',
            position: 'right',
          },
        ],
      },
      footer: {
        style: 'dark',
        links: [
          {
            title: 'Products',
            items: [
              {
                label: 'TokenFleet Switch',
                to: '/docs/switch/intro',
              },
              {
                label: 'Tokenless',
                to: '/docs/tokenless/intro',
              },
              {
                label: 'llm-bridge',
                to: '/docs/llm-bridge/intro',
              },
            ],
          },
          {
            title: 'Community',
            items: [
              {
                label: 'GitHub',
                href: 'https://github.com/byx-darwin/token-fleet-switch',
              },
            ],
          },
        ],
        copyright: `Copyright © ${new Date().getFullYear()} TokenFleet. Built with Docusaurus.`,
      },
      prism: {
        theme: require('prism-react-renderer').themes.github,
        darkTheme: require('prism-react-renderer').themes.dracula,
        additionalLanguages: ['bash', 'json', 'rust', 'toml'],
      },
      ...(algoliaConfigured
        ? {
            algolia: {
              appId: process.env.ALGOLIA_APP_ID,
              apiKey: process.env.ALGOLIA_API_KEY,
              indexName: process.env.ALGOLIA_INDEX_NAME,
            },
          }
        : {}),
    }),
};

module.exports = config;
