# TokenFleet Website

This website is built using [Docusaurus](https://docusaurus.io/), a modern static website generator.

## Installation

```bash
npm install
```

## Local Development

```bash
npm start
```

This command starts a local development server and opens up a browser window. Most changes are reflected live without having to restart the server.

## Build

```bash
npm run build
```

This command generates static content into the `build` directory and can be served using any static contents hosting service.

## Testing

```bash
npm test
```

Run tests in watch mode. Use `npm run test:run` for single run.

## Deployment

```bash
GIT_USER=<Your GitHub username> USE_SSH=true npm run deploy
```

If you are using GitHub pages for hosting, this command is a convenient way to build the website and push to the `gh-pages` branch.

## Search (Algolia DocSearch)

Optional search powered by [Algolia DocSearch](https://docsearch.algolia.com/). Search is not
enabled by default — it activates only when the required credentials are present at build time.
No credentials are committed to this repository.

To activate search:

1. Apply for DocSearch at <https://docsearch.algolia.com/> to create an index for your site.
2. Make the `token-fleet-switch` repository public (required by the DocSearch crawler).
3. Set `ALGOLIA_APP_ID`, `ALGOLIA_API_KEY`, and `ALGOLIA_INDEX_NAME` as environment variables
   in the GitHub Pages environment.
4. Rebuild and redeploy the site.

Until the credentials are set, the build stays green and the site simply ships without the
search UI.

## Custom Domain (`tokenfleet.dev`)

The site currently publishes from GitHub Pages at
`https://tokenfleet-ai.github.io/token-fleet-switch/`. To serve it from the `tokenfleet.dev`
custom domain, follow this migration checklist:

1. In DNS, create a `CNAME` record pointing `tokenfleet.dev` → `byx-darwin.github.io`
   (add `www.tokenfleet.dev` → `byx-darwin.github.io` as well if you use the `www` subdomain).
2. In this repository, create `website/static/CNAME` containing `tokenfleet.dev`.
3. In `website/docusaurus.config.js`, change `url` to `https://tokenfleet.dev` and set
   `baseUrl` to `/`, dropping the `/token-fleet-switch/` prefix.
4. Update the Algolia index name to the production site if search is live.
5. Rebuild and redeploy via the `website.yml` workflow, then verify TLS and the canonical URL.
