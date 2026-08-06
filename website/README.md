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
