# @diometra/inspector

Inspect target spacing, vertical rhythm and heading wrapping in the page you are developing. Move the floating inspector by its grip or focus the grip and use the arrow keys. Shift increases the step. Collapse the panel to see more of the page. Picking a node restricts measurements to its subtree. Include the surrounding container when comparing siblings.

## Vite

Install the packed tarball in the consuming project. From a Diometra checkout, create it with `rustup target add wasm32-unknown-unknown` and `(cd inspector && npm pack --pack-destination ../target)` after creating `target/`. The prepack script uses stable Rust and Python 3.

```sh
npm install --save-dev /path/to/diometra-inspector-0.2.0.tgz
```

```ts
// vite.config.ts
import { defineConfig } from 'vite'
import { diometra } from '@diometra/inspector/vite'

export default defineConfig({
  plugins: [diometra({ instrument: 'rhythm' })]
})
```

The plugin adds a local module to HTML processed by the Vite development server. It honors the configured base path and stays out of production builds. Use a private development server. Anyone who can reach that dev page can run its inspector.

## Direct integration

```js
import { mount, unmount } from '@diometra/inspector'

const inspector = mount({ instrument: 'wrapping' })
inspector.addEventListener('diometra-close', () => console.log('Closed'))
// Later
unmount()
```

Importing the module has no browser side effects. Call `mount()` in a browser to register and insert one `<diometra-inspector>`. For declarative use, call `define()` and add the element directly outside the subtree you want to inspect. Use a single instance. An open shadow root isolates its controls. An independent canvas draws in CSS pixels. The floating panel leaves the viewport width unchanged.

Supported instruments are `targets` (default), `rhythm` and `wrapping`. All run locally using the same Rust WebAssembly reader. The package embeds the module bytes. Strict script, WebAssembly, Trusted Types or style policies can prevent the embedded version from starting. The Chrome extension has its own execution context.

## Optional agent access

By default the component registers no tools. To offer aggregate counts on a page you own, pass `webmcp: true` or use the `webmcp` attribute. Where `document.modelContext.registerTool` is supported, `diometra_summary` returns viewport dimensions and numeric measurements for the three instruments. It accepts no arguments. Closing the inspector aborts registration. This experimental browser API does not connect to a local stdio server.

Use **Export JSON** for a frozen handoff. The file includes selectors, style facts and hit samples. Review it before sharing. The local Diometra CLI supports `diometra mcp --snapshot /absolute/path/to/file.json`. See the [integration guide](https://github.com/sebastian-software/diometra/blob/main/docs/inspector.md) for permissions, limitations and the Chrome workflow.
