# Release vawe

One tag releases the CLI and the engine. They have the same version, and `package.json` holds it.

## Each release

1. Run the tests on `main`: `bin/vawe-dev test`, `bin/vawe-dev e2e` and `make engine-test`.
2. Run the film drafts on GitHub, on a machine with no graphics card: `gh workflow run gates.yml -f e2e=true`. Run the
   `release` workflow by hand on `main` too: `gh workflow run release.yml`. It builds the four engine packages and
   publishes nothing. Continue when both pass.
3. Raise the version: `npm version minor` (or `patch`, `major`). It writes every file that holds the version, commits, and makes the tag `v<version>`.
4. Push the tag first: `git push origin v<version>`. An install downloads the engine of its version from the release, so `main` must not have the new version before the release does.
5. The workflow builds each platform, makes the GitHub release with the engine packages and their sha256 files, and publishes to npm.
6. When the release is there, push `main`: `git push`.
7. Check a clean install: `cd "$(mktemp -d)" && npm install github:vawe-hq/vawe#v<version> && npx vawe doctor`.

## The first release with the engine

npm accepts a trusted publisher only for a package that exists. So a person publishes the first version by hand.

1. Do steps 1 to 6 above. The repository variable `PUBLISH_NPM` is not set yet, so the workflow stops after the GitHub release.
2. Run `gh release download v<version> --dir dist`.
3. Run `npm login`, then `node engine/packaging/publish.mjs dist --dry-run`, then the same command without `--dry-run`.
4. On npmjs.com, open each package (`@vawe/cli` and the four `@vawe/engine-*`). Set its trusted publisher to the repository `vawe-hq/vawe` and the workflow `release.yml`.
5. In the GitHub repository settings, set the variable `PUBLISH_NPM` to `true`.

If a publish stops half way, run the same command again. It skips the packages that npm has.

## The MCP registry

The [MCP registry](https://modelcontextprotocol.io/registry/quickstart) lists `server.json`. It checks that the package on npm has the same `mcpName`, so publish to npm first. An owner of the GitHub organization runs:

```sh
brew install mcp-publisher
mcp-publisher login github
mcp-publisher publish
```

## Take a release back

`npm deprecate @vawe/cli@<version> "<reason>"`, then release a patch. Do not unpublish: npm does not let you use the version again.
