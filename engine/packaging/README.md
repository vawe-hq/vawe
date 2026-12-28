# Packaging

A `v*` tag runs `.github/workflows/release.yml`. The tag must name the version in `Cargo.toml`. The workflow builds
`darwin-arm64`, `darwin-x64`, `linux-x64` and `linux-arm64`, and attaches each binary, its `.sha256` and its npm tarball to
the GitHub release. Only `darwin-arm64` draws WebGL: its package holds ANGLE.

The `npm` job publishes `@vawe/engine-<platform>` when the repository variable `PUBLISH_NPM` is `true`. Before you set it:

1. Publish each package once by hand. npm accepts a trusted publisher only for a package that exists.
2. On npmjs.com, set the trusted publisher of each package to this repository and `release.yml`.
3. Add the packages to `optionalDependencies` in vawe's `package.json`, with exact versions.

Build one package on this Mac:

```sh
cargo build --release -p ve-cli
node packaging/third-party.mjs aarch64-apple-darwin > /tmp/THIRD-PARTY.md
node packaging/pack.mjs darwin-arm64 target/release/vawe-engine 0.0.1 /tmp/npm --third-party /tmp/THIRD-PARTY.md --angle ~/.cache/vawe-engine/angle
```

`--angle` needs `LICENSE-ANGLE` in that folder. `engine/scripts/build-angle.sh` puts it there.
