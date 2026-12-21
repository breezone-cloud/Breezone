#!/usr/bin/env sh
# Builds the page of the integrations from the manifests of the modules (site/src/integrations.mjs ->
# site/integrations.html), then compiles the site's Tailwind styles: site/src/site.css -> site/assets/site.css.
# Run before previewing the site locally; the Pages workflow runs it on every deployment.
set -eu
cd "$(dirname "$0")"
[ -d node_modules ] || npm ci --silent
node src/integrations.mjs
npm run -s build
