# Packaging

`.github/workflows/release.yml` makes the engine packages. The steps for a release are in `docs/RELEASING.md`.

| File | Does |
|---|---|
| `platforms.mjs` | the list of machines, each one an npm package `@vawe/engine-<platform>` |
| `pack.mjs` | writes one package folder: the binary, ANGLE on darwin-arm64, the licences |
| `third-party.mjs` | writes `THIRD-PARTY.md` from the crates in the binary |
| `publish.mjs` | publishes the engine packages, then `@vawe/cli` with those packages as `optionalDependencies` |
| `version.mjs` | copies the version of `package.json` into `Cargo.toml` and `Cargo.lock` |

`package.json` in git has no `optionalDependencies`: `npm ci` fails on a package that is not published yet. `publish.mjs` adds them to the published manifest only.

Make one package on this Mac, from the root of the checkout:

```sh
make engine
cd engine
node packaging/third-party.mjs aarch64-apple-darwin > /tmp/THIRD-PARTY.md
node packaging/pack.mjs darwin-arm64 target/release/vawe-engine 0.0.0 /tmp/npm --third-party /tmp/THIRD-PARTY.md --angle ~/.cache/vawe-engine/angle
```
