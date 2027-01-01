# Release vawe

One tag releases the CLI and the engine. They have the same version, and `package.json` holds it.

vawe is in beta while the first number is 0. The workflow marks each 0.x release as a pre-release on GitHub.

## Each release

1. Run the tests on `main`: `bin/vawe-dev test`, `bin/vawe-dev e2e` and `make engine-test`.
2. Run the film drafts on GitHub, on Linux with no WebGL: `gh workflow run gates.yml -f e2e=true`. There, each
   WebGL page must be refused with the reason; the WebGL films render in step 1, on a Mac with Apple silicon. Run the
   `release` workflow by hand on `main` too: `gh workflow run release.yml`. It builds the four engine packages and
   publishes nothing. Continue when both pass.
3. Write the release notes in `docs/releases/v<version>.md` and commit them. A release that takes away a command or a flag raises the first number, or in the beta the second.
4. Raise the version: `npm version minor` (or `patch`, `major`). It writes every file that holds the version, commits, and makes the tag `v<version>`.
5. Run `bin/vawe-dev release-check`. It checks the tree, the version number, the tag, the notes and the package. Then it installs the package in an empty folder and draws a frame. Continue only when all checks pass.
6. Push the tag first: `git push origin v<version>`. An install downloads the engine of its version from the release, so `main` must not have the new version before the release does.
7. The workflow builds each platform and draws a frame with each engine on a clean machine. Then it makes the GitHub release with the notes, the engine packages and their sha256 files, and publishes to npm.
8. Run `bin/vawe-dev release-check --published`. It checks each engine file, then installs vawe from the release and draws a frame.
9. Push `main`: `git push`.
10. In the `vawe-hq/vawe-site` repository, add the release to `site/lib/content/changelog.ts` and a short film of it to `site/lib/films.ts`. The page is https://vawe.dev/changelog.

## The first release with the engine

npm accepts a trusted publisher only for a package that exists. So a person publishes the first version by hand.

1. Do steps 1 to 10 above. The repository variable `PUBLISH_NPM` is not set yet, so the workflow stops after the GitHub release.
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
