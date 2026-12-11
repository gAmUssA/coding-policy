---
bump: patch
---
### Changed

- **The Tessl manifest `repository` URL is lowercase** (`https://github.com/gamussa/coding-policy`). GitHub treats the case as one repository, and `acr migrate tessl-plugin` compares it case-sensitively with the Tessl name `gamussa/coding-policy`, refusing `invalid_source` otherwise. First step of the ACR migration prep (bean `cp-7dfu`).
