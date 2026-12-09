The release workflow (`.github/workflows/release.yml`) runs on a `v*` tag and attaches
`vawe-engine-<platform>` (and its `.sha256`) to the GitHub release, for `darwin-arm64`,
`darwin-x64`, `linux-x64` and `linux-arm64`.

Each file becomes `bin/vawe-engine` in the npm package `@vawe/engine-<platform>`, which the
vawe CLI lists as an optional dependency. Package a platform with `node packaging/pack.mjs <platform> <binary> <version> <outdir>`.
