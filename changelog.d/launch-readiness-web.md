---
bump: minor
---
### Added

- **Static launch-readiness gate for web repos**. `onboard-repo/scaffold.sh --web` also scaffolds `.github/workflows/launch-readiness.yml` and `.github/launch-readiness/check.sh`, which scan the built site on each pull request: missing `lang`, viewport or title and a shipped `debugger` fail; description, canonical, Open Graph, favicon, `robots.txt`, `sitemap.xml`, `404.html` and `console.log` warn; a scan that finds no HTML document exits 2 and never passes. Native checks replace the preflight.sh dependency evaluated in #135 ([ADR 0042](docs/adr/0042-native-launch-readiness-checks.md)). Proven by `test_launch_readiness.sh` (accept and reject through the CLI) and two `--web` cases in `test_scaffold.sh`. Closes #135.
