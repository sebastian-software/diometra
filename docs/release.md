# Diometra CLI releases

The CLI and MCP server share one binary and the version in [cli/Cargo.toml](../cli/Cargo.toml). The first planned CLI tag is `cli-v0.1.0`. The Inspector has its own version, npm package and `inspector-v*` workflow.

## Try a build before publication

Run **CLI release** from GitHub Actions on a branch containing the workflow, or use a pull request that touches the CLI or release files. Download the combined `diometra-cli` artifact. Manual runs and pull requests only produce artifacts. The Homebrew formula in a preview points to future release URLs, so test the archive directly.

| Host | Archive |
| --- | --- |
| macOS, Apple Silicon | `diometra-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `diometra-x86_64-apple-darwin.tar.gz` |
| Linux, ARM64 | `diometra-aarch64-unknown-linux-gnu.tar.gz` |
| Linux, x86-64 | `diometra-x86_64-unknown-linux-gnu.tar.gz` |

Linux builds target glibc on Ubuntu 24.04. Earlier distributions and musl are untested. macOS builds have no Developer ID signature or notarization.

From the extracted artifact directory, verify the checksums and unpack the archive for your platform. This example uses Apple Silicon. On Linux use `sha256sum --check SHA256SUMS`.

```sh
shasum -a 256 -c SHA256SUMS
tar -xzf diometra-aarch64-apple-darwin.tar.gz
./diometra --version
mkdir -p "$HOME/.local/bin"
install -m 755 diometra "$HOME/.local/bin/diometra"
```

Add that directory to your PATH or point your MCP client at the installed executable. Offline reports need only the binary. For a live review, [open a dedicated Chrome session](../README.md#start-with-a-screenshot) with agent-browser or use [direct CDP](../README.md#use-a-running-browser) with an authorized browser. These CLI builds omit the optional [Inspector overlay](inspector.md).

## Install the skill independently

Unpack `diometra-skill.tar.gz` into a skill directory supported by your agent. For example, to install in a project's `.agents/skills` from the directory containing the archive, run the following command.

```sh
mkdir -p .agents/skills
tar -xzf diometra-skill.tar.gz -C .agents/skills
```

The same instructions are available through `diometra skill`. For a known requirement on a frozen contract, use `diometra skill contract` or the packaged `diometra/references/contract.md`. The binary does not write agent configuration or install skills. You can use the CLI directly, enable its MCP tools, or combine either with a separate web review skill.

## Prepare a release

From the repository root, smoke-test the native package on a supported host with stable Rust and Python 3.

```sh
cargo build --locked --release -p diometra
python3 -B tools/cli_release.py pack "$(rustc -vV | sed -n 's/^host: //p')"
python3 -B tools/test_cli_release.py
```

Each native runner checks the archived executable's version, embedded skill and offline target measurement. Assembly combines all four downloads, generates the formula from their SHA-256 digests and checks all six files against `SHA256SUMS`.

The CLI and standalone skill include both [license options](../LICENSE). Native archives also include [third-party notices](../THIRD_PARTY_NOTICES.md) and Impeccable’s license.

Only pushing a stable `cli-vX.Y.Z` tag matching the CLI version publishes a GitHub Release. Review a successful preview and the commit being tagged first. A tag rebuilds all four archives. Use that release's formula and checksums together.

## Hand off to Homebrew

After publication, download the release into an empty directory, verify it, and review the generated formula.

```sh
gh release download cli-v0.1.0 --repo sebastian-software/diometra
shasum -a 256 -c SHA256SUMS
ruby -c diometra.rb
```

Copy the reviewed `diometra.rb` to `Formula/diometra.rb` in a linked worktree of [sebastian-software/homebrew-tap](https://github.com/sebastian-software/homebrew-tap). Follow the [mdtheme update workflow](https://github.com/sebastian-software/homebrew-tap/blob/main/.github/workflows/update-mdtheme.yml) to install and test the candidate in a read-only job before a separate tap update. A future poller should select stable CLI tags explicitly because the latest release can be an Inspector build. Diometra CI has no write access to the tap.

Once the formula lands, users can run `brew install sebastian-software/tap/diometra` and `brew test sebastian-software/tap/diometra`.
