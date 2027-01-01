# Articles

One file per article and per language: `fr/shelly-pro-3em.md` is published at
`https://breezone.cloud/fr/articles/shelly-pro-3em/`. Its translations keep the same file name, in `en/` and `es/`;
a language without the article does not show it.

```markdown
---
title: Essai du Shelly Pro 3EM
description: Ce que Breezone lit, la précision face au Linky, l'installation au tableau.
date: 2027-01-15
brands: [shelly] # addresses of the brands (docs/brands): each brand page then links to the article
cover: ../images/shelly-pro-3em.jpg # optional, 1200 × 630 or larger
coverAlt: Le Shelly Pro 3EM dans un tableau électrique
draft: true # visible with `npm run dev` only; remove the line to publish
---

Text in Markdown, pictures included: ![Le tableau ouvert](../images/shelly-pro-3em-tableau.jpg)
```

Pictures go in `images/`; the build resizes them. `updated: 2027-03-02` shows the date of a later correction.
