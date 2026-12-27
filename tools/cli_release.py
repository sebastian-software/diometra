"""Build and smoke-test one native CLI archive, then assemble a GitHub release."""

import argparse
import gzip
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile


TARGETS = (
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-gnu",
)
LICENSES = ("LICENSE", "LICENSE-MIT", "LICENSE-APACHE")
SKILL = Path("skills/diometra/SKILL.md")
INVESTIGATE = SKILL.parent / "references/investigate.md"
CONTRACT_GUIDE = SKILL.parent / "references/contract.md"


def cli_package():
    metadata = subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"]
    )
    return next(p for p in json.loads(metadata)["packages"] if p["name"] == "diometra")


def write_archive(path, entries):
    # Keep local account names and build timestamps out of published assets.
    with gzip.GzipFile(str(path), "wb", mtime=0) as compressed:
        with tarfile.open(fileobj=compressed, mode="w") as archive:
            for source, name in entries:
                source = Path(source)
                with source.open("rb") as stream:
                    info = source.stat()
                    entry = tarfile.TarInfo(name)
                    entry.mode = info.st_mode & 0o777
                    entry.size = info.st_size
                    archive.addfile(entry, stream)


def pack(directory, target, binary, version):
    rustc = subprocess.check_output(["rustc", "-vV"], text=True)
    if f"host: {target}" not in rustc.splitlines():
        raise SystemExit(f"Use a native {target} runner")
    path = directory / f"diometra-{target}.tar.gz"
    notices = ["THIRD_PARTY_NOTICES.md", "LICENSES/impeccable.txt"]
    notices.extend(LICENSES)
    write_archive(path, [(binary, "diometra")] + [(name, name) for name in notices])

    # Run the packaged executable outside the checkout, as an end user would.
    with tempfile.TemporaryDirectory() as work, tarfile.open(path) as archive:
        exe = Path(work) / "diometra"
        for name in LICENSES:
            if archive.extractfile(name).read() != Path(name).read_bytes():
                raise SystemExit(f"Wrong license text in {name}")
        entry = archive.getmember("diometra")
        if not entry.isfile():
            raise SystemExit("Expected a regular executable")
        exe.write_bytes(archive.extractfile(entry).read())
        exe.chmod(entry.mode & 0o777)

        def run(*args):
            return subprocess.check_output([exe, *args], cwd=work)

        if run("--version") != f"diometra {version}\n".encode():
            raise SystemExit("Wrong CLI version")
        if (run("skill") != SKILL.read_bytes() or run("skill", "contract") != CONTRACT_GUIDE.read_bytes()
                or run("skill", "investigate") != INVESTIGATE.read_bytes()):
            raise SystemExit("Packaged skill differs from source")
        fixture = Path("examples/targets.json").resolve()
        result = json.loads(run("report", fixture, "targets", "intersection"))
        if result["coverage"]["intersectingPairs"] != 1:
            raise SystemExit("Offline measurement failed")


def checksum(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def assemble(directory, package, tag):
    version = package["version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise SystemExit("Expected a stable CLI version")
    if tag is not None and tag != f"cli-v{version}":
        raise SystemExit(f"Expected tag cli-v{version}")
    base = f'{package["repository"]}/releases/download/cli-v{version}'
    hashes = {}
    for target in TARGETS:
        path = directory / f"diometra-{target}.tar.gz"
        hashes[path.name] = checksum(path)

    def asset(target):
        name = f"diometra-{target}.tar.gz"
        return f'url "{base}/{name}"\n      sha256 "{hashes[name]}"'

    formula = directory / "diometra.rb"
    formula.write_text(f'''class Diometra < Formula
  desc "Measure rendered interfaces and inspect browser snapshots"
  homepage "{package["homepage"]}"
  version "{version}"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    if Hardware::CPU.arm?
      {asset("aarch64-apple-darwin")}
    else
      {asset("x86_64-apple-darwin")}
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      {asset("aarch64-unknown-linux-gnu")}
    else
      {asset("x86_64-unknown-linux-gnu")}
    end
  end

  def install
    bin.install "diometra"
    doc.install "THIRD_PARTY_NOTICES.md", "LICENSES", "LICENSE", "LICENSE-MIT", "LICENSE-APACHE"
  end

  test do
    assert_match version.to_s, shell_output("#{{bin}}/diometra --version")
  end
end
''')
    skill = directory / "diometra-skill.tar.gz"
    write_archive(skill, [(SKILL, "diometra/SKILL.md"),
                          (INVESTIGATE, "diometra/references/investigate.md"),
                          (CONTRACT_GUIDE, "diometra/references/contract.md")]
                  + [(name, f"diometra/{name}") for name in LICENSES])
    for path in (skill, formula):
        hashes[path.name] = checksum(path)
    (directory / "SHA256SUMS").write_text(
        "".join(f"{digest}  {name}\n" for name, digest in sorted(hashes.items()))
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=Path("target/cli-release"))
    commands = parser.add_subparsers(dest="command", required=True)
    native = commands.add_parser("pack")
    native.add_argument("target", choices=TARGETS)
    native.add_argument("--binary", type=Path, default=Path("target/release/diometra"))
    commands.add_parser("assemble").add_argument("--tag")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    package = cli_package()
    if args.command == "pack":
        pack(args.out, args.target, args.binary, package["version"])
    else:
        assemble(args.out, package, args.tag)
