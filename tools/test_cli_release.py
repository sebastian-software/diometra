"""Contract checks for the CLI release assets, including the Homebrew handoff."""

import hashlib
from pathlib import Path
import tarfile
import tempfile
import unittest

from cli_release import CONTRACT_GUIDE, INVESTIGATE, SKILL, TARGETS, assemble, cli_package


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.directory = Path(temp.name)
        self.package = cli_package()
        self.tag = "cli-v" + self.package["version"]

    def test_requires_matching_cli_tag(self):
        for tag in ("inspector-v0.2.0", "cli-v99.0.0", self.tag + "-rc1"):
            with self.subTest(tag=tag), self.assertRaises(SystemExit):
                assemble(self.directory, self.package, tag)

    def test_requires_all_platforms(self):
        with self.assertRaises(FileNotFoundError):
            assemble(self.directory, self.package, None)
        self.assertFalse((self.directory / "diometra.rb").exists())

    def test_tap_and_checksums_match_downloads(self):
        expected = {}
        for target in TARGETS:
            name = f"diometra-{target}.tar.gz"
            content = f"fixture for {target}".encode()
            (self.directory / name).write_bytes(content)
            expected[name] = hashlib.sha256(content).hexdigest()

        assemble(self.directory, self.package, self.tag)
        formula = (self.directory / "diometra.rb").read_text()
        self.assertEqual(self.package["license"], "MIT OR Apache-2.0")
        self.assertIn('license any_of: ["MIT", "Apache-2.0"]', formula)
        for name, digest in expected.items():
            url = f"https://github.com/sebastian-software/diometra/releases/download/{self.tag}/{name}"
            self.assertIn(f'url "{url}"\n      sha256 "{digest}"', formula)
        with tarfile.open(self.directory / "diometra-skill.tar.gz") as archive:
            for name in ("LICENSE", "LICENSE-MIT", "LICENSE-APACHE"):
                self.assertEqual(archive.extractfile("diometra/" + name).read(), Path(name).read_bytes())
            self.assertEqual(archive.extractfile("diometra/SKILL.md").read(), SKILL.read_bytes())
            self.assertEqual(archive.extractfile("diometra/references/investigate.md").read(), INVESTIGATE.read_bytes())
            self.assertEqual(archive.extractfile("diometra/references/contract.md").read(),
                             CONTRACT_GUIDE.read_bytes())
        for name in ("diometra.rb", "diometra-skill.tar.gz"):
            expected[name] = hashlib.sha256((self.directory / name).read_bytes()).hexdigest()
        checksums = (self.directory / "SHA256SUMS").read_text().splitlines()
        self.assertCountEqual(checksums, [f"{v}  {k}" for k, v in expected.items()])


if __name__ == "__main__":
    unittest.main()
