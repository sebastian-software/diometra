# One inspector, several entry points

| Where you are | How to start |
| --- | --- |
| Diometra demo | Build [the page](../site/README.md), open it and choose **Inspect this page**. Compare the 4 px and 8 px settings in the target spacing demo. |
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

[The workflow](../.github/workflows/inspector.yml) builds, tests and uploads one GitHub Actions artifact called `inspector` on pull requests, pushes to main, manual runs and `inspector-v*` tags. It includes the static site, skill, npm tarball, standalone JavaScript and extension ZIP. Run `node tools/check_extension.mjs` with `CHROME` pointing at Chrome for Testing after building the CLI, site, npm tarball and extension. The test uses a local fixture, a temporary profile, a real export, a simulated save picker and a Vite app under `target/`. Set `WEBMCP=1` to enable experimental browser features for that test process.

For the first public release of `@diometra/inspector@0.2.0`, download and
extract the tested `inspector` artifact. From its root, run
`bash publish-inspector.sh --dry-run` to check the package without logging in.
Then run `bash publish-inspector.sh` in an interactive terminal. npm handles
the login and second factor. The script publishes the existing archive with
public access and verifies its SHA-512 integrity and the latest tag against
the public registry. It also works as `tools/publish-inspector.sh` in a checkout
with the archive under `target/`. This step only publishes the npm package.

The npm and Chrome publishing jobs default to off. Use protected release tags and environments. A push of `inspector-v0.2.0` illustrates the tag format. Both package and manifest versions must match the tag. Bump both before each subsequent release. The publish jobs consume the tested archives.

- **Chrome Web Store.** Upload the first ZIP through the [developer dashboard](https://developer.chrome.com/docs/webstore/api). Complete the listing, enable the Web Store API and add the [service account](https://developer.chrome.com/docs/webstore/service-accounts) to the publisher. Configure Google Workload Identity Federation for the repository and protected releases. Set `CWS_PROVIDER`, `CWS_SERVICE_ACCOUNT`, `CWS_PUBLISHER` and `CWS_ITEM` in the `chrome-web-store` environment. Set the repository variable `PUBLISH_INSPECTOR_CHROME=true` only once ready. The job obtains a short-lived access token, uploads the ZIP, checks processing and submits for review via the [v2 API](https://developer.chrome.com/docs/webstore/using-api). Store review and rollout can take longer. The unpacked development install still needs a manual reload. A store install receives browser updates. All executable JS and Wasm ship in the ZIP under the [Manifest V3 rules](https://developer.chrome.com/docs/extensions/develop/migrate/remote-hosted-code).
- **npm.** Verify ownership of `@diometra` and configure [trusted publishing](https://docs.npmjs.com/trusted-publishers/) for `@diometra/inspector`, repository `sebastian-software/diometra`, workflow `inspector.yml` and environment `npm`. Complete any required package bootstrap first. Set the repository variable `PUBLISH_INSPECTOR_NPM=true`. The workflow uses OIDC and public access with provenance.
- **Site.** After a successful build on `main`, the workflow deploys only `target/site` to [diometra.dev](https://diometra.dev/) via GitHub Pages. Pull requests and release tags do not deploy the site.
