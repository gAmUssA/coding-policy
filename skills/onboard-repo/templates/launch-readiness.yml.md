name: Launch Readiness

# Static launch-readiness checks on the built site, on every pull request.
# Scaffolded by the coding-policy `onboard-repo` skill (`setup.sh web`);
# refresh it with `setup.sh web --override` rather than editing by hand.
#
# Set BUILD_COMMAND and WEB_ROOT for this repo. WEB_ROOT is the built output
# directory (dist, build, public), never raw templates. An error finding or an
# empty scan fails the job; warnings are listed and never fail it.

on:
  pull_request:
    types: [opened, synchronize, reopened]

permissions:
  contents: read

env:
  BUILD_COMMAND: "npm ci && npm run build"
  WEB_ROOT: dist

jobs:
  launch-readiness:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - name: Build
        run: bash -c "$BUILD_COMMAND"
      - name: Scan the built site
        run: bash .github/launch-readiness/check.sh "$WEB_ROOT"
