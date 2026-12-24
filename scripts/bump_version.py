"""Update the Rust, Python, lockfile, and API reference versions together."""

from __future__ import annotations

import argparse
import re
import tomllib
from pathlib import Path

VERSION_PATTERN = re.compile(
    r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\Z"
)
MANIFESTS = (
    (Path("Cargo.toml"), "package", "mt5-bridge"),
    (Path("crates/mt5-bridge-py/Cargo.toml"), "package", "mt5-bridge-py"),
    (Path("fuzz/Cargo.toml"), "package", "mt5-bridge-fuzz"),
    (Path("crates/mt5-bridge-py/pyproject.toml"), "project", "mt5-bridge-py"),
)
LOCKFILES = (
    (Path("Cargo.lock"), ("mt5-bridge", "mt5-bridge-py")),
    (Path("fuzz/Cargo.lock"), ("mt5-bridge", "mt5-bridge-fuzz")),
)


def _read_manifest_version(path: Path, section: str, package_name: str) -> str:
    metadata = tomllib.loads(path.read_text(encoding="utf-8"))[section]
    if metadata["name"] != package_name:
        raise ValueError(f"{path} does not describe {package_name}")
    return metadata["version"]


def _replace_manifest_version(
    path: Path, section: str, package_name: str, current: str, target: str
) -> str:
    if _read_manifest_version(path, section, package_name) != current:
        raise ValueError(f"{path} version does not match root Cargo.toml ({current})")

    pattern = re.compile(rf'(?m)^(\s*version\s*=\s*"){re.escape(current)}(".*)$')
    updated, count = pattern.subn(
        rf"\g<1>{target}\g<2>", path.read_text(encoding="utf-8")
    )
    if count != 1:
        raise ValueError(f"expected one version entry in {path}, found {count}")
    return updated


def _replace_lockfile_versions(
    path: Path, package_names: tuple[str, ...], current: str, target: str
) -> str:
    text = path.read_text(encoding="utf-8")
    packages = tomllib.loads(text)["package"]
    for package_name in package_names:
        matches = [package for package in packages if package["name"] == package_name]
        if len(matches) != 1 or matches[0]["version"] != current:
            raise ValueError(
                f"{path} does not contain exactly one {package_name} {current} package"
            )

    block_pattern = re.compile(r"(?ms)^\[\[package\]\]\n.*?(?=^\[\[package\]\]|\Z)")
    updated_counts = {name: 0 for name in package_names}

    def update_block(match: re.Match[str]) -> str:
        block = match.group(0)
        name_match = re.search(r'(?m)^name = "([^"]+)"$', block)
        if name_match is None or name_match.group(1) not in updated_counts:
            return block
        package_name = name_match.group(1)
        pattern = re.compile(rf'(?m)^(version\s*=\s*"){re.escape(current)}("$)')
        updated_block, count = pattern.subn(rf"\g<1>{target}\g<2>", block)
        if count != 1:
            raise ValueError(
                f"expected one {package_name} version entry in {path}, found {count}"
            )
        updated_counts[package_name] += 1
        return updated_block

    updated = block_pattern.sub(update_block, text)
    if any(count != 1 for count in updated_counts.values()):
        raise ValueError(f"could not update every package version in {path}")
    return updated


def bump_version(root: Path, target: str) -> None:
    if VERSION_PATTERN.fullmatch(target) is None:
        raise ValueError("version must use the stable MAJOR.MINOR.PATCH format")

    root = root.resolve()
    root_manifest = root / "Cargo.toml"
    current = _read_manifest_version(root_manifest, "package", "mt5-bridge")
    if current == target:
        raise ValueError(f"version is already {target}")

    replacements: dict[Path, str] = {}
    for relative_path, section, package_name in MANIFESTS:
        path = root / relative_path
        replacements[path] = _replace_manifest_version(
            path, section, package_name, current, target
        )

    for relative_path, package_names in LOCKFILES:
        path = root / relative_path
        replacements[path] = _replace_lockfile_versions(
            path, package_names, current, target
        )

    reference = root / "docs/reference/rust-api.md"
    text = reference.read_text(encoding="utf-8")
    pattern = re.compile(rf"\(version {re.escape(current)}\)\.")
    updated, count = pattern.subn(f"(version {target}).", text)
    if count != 1:
        raise ValueError(
            f"expected one current version reference in {reference}, found {count}"
        )
    replacements[reference] = updated

    for path, content in replacements.items():
        path.write_text(content, encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "version", help="new stable version in MAJOR.MINOR.PATCH format"
    )
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    try:
        bump_version(root, args.version)
    except (OSError, KeyError, tomllib.TOMLDecodeError, ValueError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
