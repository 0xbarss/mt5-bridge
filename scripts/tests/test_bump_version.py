import tempfile
import tomllib
import unittest
from pathlib import Path

from scripts.bump_version import bump_version


class BumpVersionTests(unittest.TestCase):
    def setUp(self):
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        self._write(
            "Cargo.toml",
            '[package]\nname = "mt5-bridge"\nversion = "0.6.0"\n',
        )
        self._write(
            "crates/mt5-bridge-py/Cargo.toml",
            '[package]\nname = "mt5-bridge-py"\nversion = "0.6.0"\n',
        )
        self._write(
            "fuzz/Cargo.toml",
            '[package]\nname = "mt5-bridge-fuzz"\nversion = "0.6.0"\n',
        )
        self._write(
            "crates/mt5-bridge-py/pyproject.toml",
            '[project]\nname = "mt5-bridge-py"\nversion = "0.6.0"\n',
        )
        self._write(
            "Cargo.lock",
            self._lockfile(("mt5-bridge", "mt5-bridge-py", "clap_lex")),
        )
        self._write(
            "fuzz/Cargo.lock",
            self._lockfile(("mt5-bridge", "mt5-bridge-fuzz")),
        )
        self._write(
            "docs/reference/rust-api.md",
            "API reference for mt5-bridge (version 0.6.0).\n",
        )

    def tearDown(self):
        self.temporary_directory.cleanup()

    def _write(self, relative_path: str, content: str) -> None:
        path = self.root / relative_path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")

    @staticmethod
    def _lockfile(package_names: tuple[str, ...]) -> str:
        return "".join(
            f'[[package]]\nname = "{name}"\nversion = "0.6.0"\n\n'
            for name in package_names
        )

    def test_updates_all_manifests_locks_and_current_api_reference(self):
        bump_version(self.root, "0.7.0")

        manifest_paths = (
            "Cargo.toml",
            "crates/mt5-bridge-py/Cargo.toml",
            "fuzz/Cargo.toml",
            "crates/mt5-bridge-py/pyproject.toml",
        )
        for relative_path in manifest_paths:
            with self.subTest(path=relative_path):
                self.assertIn(
                    'version = "0.7.0"', (self.root / relative_path).read_text()
                )

        lockfile_packages = {
            "Cargo.lock": ("mt5-bridge", "mt5-bridge-py"),
            "fuzz/Cargo.lock": ("mt5-bridge", "mt5-bridge-fuzz"),
        }
        root_packages = tomllib.loads((self.root / "Cargo.lock").read_text())["package"]
        root_versions = {
            package["name"]: package["version"] for package in root_packages
        }
        for relative_path, package_names in lockfile_packages.items():
            packages = tomllib.loads((self.root / relative_path).read_text())["package"]
            versions = {package["name"]: package["version"] for package in packages}
            for package_name in package_names:
                with self.subTest(path=relative_path, package=package_name):
                    self.assertEqual(versions[package_name], "0.7.0")

        self.assertEqual(root_versions["clap_lex"], "0.6.0")
        self.assertIn(
            "(version 0.7.0)", (self.root / "docs/reference/rust-api.md").read_text()
        )

    def test_rejects_version_drift_before_writing_any_file(self):
        pyproject = self.root / "crates/mt5-bridge-py/pyproject.toml"
        pyproject.write_text(
            '[project]\nname = "mt5-bridge-py"\nversion = "0.5.0"\n',
            encoding="utf-8",
        )
        before = {
            path: (self.root / path).read_bytes()
            for path in (
                "Cargo.toml",
                "crates/mt5-bridge-py/Cargo.toml",
                "fuzz/Cargo.toml",
                "crates/mt5-bridge-py/pyproject.toml",
            )
        }

        with self.assertRaisesRegex(ValueError, "version does not match"):
            bump_version(self.root, "0.7.0")

        for path, content in before.items():
            with self.subTest(path=path):
                self.assertEqual((self.root / path).read_bytes(), content)

    def test_rejects_lockfile_drift_before_writing_manifests(self):
        lockfile = self.root / "Cargo.lock"
        lockfile.write_text(
            lockfile.read_text(encoding="utf-8").replace(
                'name = "mt5-bridge"\nversion = "0.6.0"',
                'name = "mt5-bridge"\nversion = "0.5.0"',
            ),
            encoding="utf-8",
        )
        manifest = self.root / "Cargo.toml"
        before = manifest.read_bytes()

        with self.assertRaisesRegex(
            ValueError, "does not contain exactly one mt5-bridge"
        ):
            bump_version(self.root, "0.7.0")

        self.assertEqual(manifest.read_bytes(), before)

    def test_rejects_non_stable_version_format(self):
        with self.assertRaisesRegex(ValueError, "stable MAJOR.MINOR.PATCH"):
            bump_version(self.root, "v0.7.0")

    def test_rejects_same_version(self):
        with self.assertRaisesRegex(ValueError, "already 0.6.0"):
            bump_version(self.root, "0.6.0")


if __name__ == "__main__":
    unittest.main()
