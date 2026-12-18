# One inspector, several entry points

| Where you are | How to start |
| --- | --- |
| Diometra playground | Open the [playground](https://diometra.dev/playground/#inspect) and choose **Open inspector**. Compare the 4 px and 8 px settings in the target spacing demo. |
| App, component library or Storybook | [Install the inspector](../inspector/README.md) and call `mount()` on demand or use the development-only Vite plugin. |
| Existing Chrome tab | [Load the extension](../extension/README.md) and click its toolbar action. Chrome can resize the viewport for a side panel. |
| Disposable agent-browser session | Embed the inspector in the CLI using the build below. The command operates on the attached page until navigation. |

All four entry points share a shadow-root UI, the [probe](../probes/measure.js), the [Rust reader](../measurement/src/lib.rs) and [drawing code](../inspector/draw.js). The embedded version loads in the page context. Use the extension when the application is outside your control. Scope selection and measurement limits are documented in the [extension guide](../extension/README.md).

## CLI build with the optional component

```sh
rustup target add wasm32-unknown-unknown
python3 -B tools/build_inspector.py
DIOMETRA_EMBED_INSPECTOR=1 cargo build --release --locked
target/release/diometra inspector demo
target/release/diometra inspector demo close
```

Build the JavaScript again after changes to the component or core. Regular native builds remain independent of Python and the Wasm toolchain. The embedded build includes the generated bundle at compile time. No MCP method injects the UI.

## Review a component behind a login

1. Open the portal yourself and start the extension on that tab. Pick a component or its parent. The browser manages the login.
2. Select **Save for agent** to choose a local JSON file. Use a dedicated file, for example `diometra-review.json`. Each **Update file** click writes the current measurement once. The handle is forgotten on disconnection. Where the picker is unavailable, choose **Export JSON** and use the downloaded file.
3. Configure the agent’s stdio MCP server with the command `diometra` and arguments `["mcp","--snapshot","/absolute/path/to/diometra-review.json"]`. Use an account and destination appropriate for the page data.
4. Ask the agent to call `snapshot` with `{}`. Use `report` or `attention` with the resulting `measurementId`. After saving a change, call `snapshot` again to read a new version. The first ID still represents the earlier file. Use `release` for obsolete IDs.

Only these four tools are available in snapshot mode. The agent cannot select another path, request a browser action or refresh the portal through this server. Files are limited to 48 MB. No socket, extension host installation or browser debugging permission is required. The MCP client may forward results to a remote model. Inspect selectors and computed style facts for sensitive content before sharing. This workflow does not transfer cookies, storage or field values. It cannot revoke data already given to a client.

## WebMCP

The demo opts into the experimental [WebMCP API](https://developer.chrome.com/docs/ai/webmcp/updates) while the inspector is open. An agent supported by the browser can request the aggregate `diometra_summary` tool. The extension does not register tools in third-party pages. There is no automatic forwarding to a desktop agent. To explore a bidirectional connection later, [Native Messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging) would require a local host, an allowlist of extension IDs and a separate explicit authorization design.

## Build and release

[The workflow](../.github/workflows/publish.yml) builds, tests and uploads one GitHub Actions artifact called `inspector` on pull requests, pushes to main, manual runs and `inspector-v*` tags. It includes the static site, skill, npm tarball, standalone JavaScript and extension ZIP. Run `node tools/check_extension.mjs` with `CHROME` pointing at Chrome for Testing after building the CLI, site, npm tarball and extension. The test uses a local fixture, a temporary profile, a real export, a simulated save picker and a Vite app under `target/`. Set `WEBMCP=1` to enable experimental browser features for that test process.

The first release, [0.2.0](https://www.npmjs.com/package/@diometra/inspector/v/0.2.0),
was published manually. To verify the current version, run the workflow on
`main` with `verify_published` selected. It downloads the public archive, checks
SHA-512 against the registry and exercises it with Vite. For 0.2.0 it also
checks the recorded SHA-256. Verification neither deploys Pages nor requests
an OIDC token.

For subsequent releases, bump the package and extension together and push a
protected `inspector-vX.Y.Z` tag. The workflow compares the tag with both versions,
runs the tests and publishes the tested archive when enabled. The npm job needs
no stored token. For a local check, place the archive, checksum and script from
one Actions artifact in a directory and run `bash publish-inspector.sh --dry-run`.
Without the flag, the interactive script can publish a new version with npm login
and two-factor authentication.

- **Chrome Web Store.** Upload the first ZIP through the [developer dashboard](https://developer.chrome.com/docs/webstore/api). Complete the listing, enable the Web Store API and add the [service account](https://developer.chrome.com/docs/webstore/service-accounts) to the publisher. Configure Google Workload Identity Federation for the repository and protected releases. Set `CWS_PROVIDER`, `CWS_SERVICE_ACCOUNT`, `CWS_PUBLISHER` and `CWS_ITEM` in the `chrome-web-store` environment. Set the repository variable `PUBLISH_INSPECTOR_CHROME=true` only once ready. The job obtains a short-lived access token, uploads the ZIP, checks processing and submits for review via the [v2 API](https://developer.chrome.com/docs/webstore/using-api). Store review and rollout can take longer. The unpacked development install still needs a manual reload. A store install receives browser updates. All executable JS and Wasm ship in the ZIP under the [Manifest V3 rules](https://developer.chrome.com/docs/extensions/develop/migrate/remote-hosted-code).
- **npm.** Verify ownership of `@diometra` and configure [trusted publishing](https://docs.npmjs.com/trusted-publishers/) for `@diometra/inspector`, repository `sebastian-software/diometra`, workflow `publish.yml` and environment `npm`. Complete any required package bootstrap first. Set the repository variable `PUBLISH_INSPECTOR_NPM=true`. The workflow uses OIDC and public access with provenance.
- **Site.** After a successful build on `main`, the workflow deploys only `target/pages` to [diometra.dev](https://diometra.dev/) via GitHub Pages. Pull requests and release tags do not deploy the site.
