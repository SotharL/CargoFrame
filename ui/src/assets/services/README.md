# The services' own logos

CargoFrame shows a service's own logo in *Connections* (its row in *New connection* and its card) when a file for it
is here, and its initial in its colour when there is none. None is in the repository: the logos belong to their
owners, so whoever adds one takes it from the owner's own brand or press kit and follows its terms (most allow a
logo to show that a tool connects to the service, unchanged, without suggesting a partnership).

- **The program's own services:** `<kind>.svg` here, the kind as CargoFrame names it: `jira.svg`, `github.svg`,
  `slack.svg`, `discord.svg`, `teams.svg`, `google.svg`, `reddit.svg`, `claude.svg`, `notion.svg`, `x.svg`,
  `bluesky.svg`, `instagram.svg`. Square, about 28 × 28 px when shown; an SVG with no script and nothing it loads.
- **Downloaded connectors:** the pack's own `connectors/<id>/icon.svg` (see `docs/connector-packs.md`); the pack
  tool refuses one with a script or anything it loads.

The files are copied into the build as they are (Vite emits each as a file of its own), so they cost the windows'
script nothing.
