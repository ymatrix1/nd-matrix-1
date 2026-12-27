#!/usr/bin/env python3
"""Developer ID signing and Apple notarization of the macOS release (docs/RELEASING.md).

Inactive unless the repository has all the secrets in `SECRETS`: with none of them `setup` does
nothing and the release is built unsigned, with only some of them it fails.

    setup             import both certificates into a temporary keychain, export the settings
    binaries --target sign the programs and plugin bundles in target/, then notarize them
    cleanup           delete the temporary keychain and the API key file

`release_installers.py` calls `sign_code`, `sign_disk_image`, `installer_sign_args` and
`notarize_and_staple`; each does nothing when `setup` has not run.
"""

from __future__ import annotations

import argparse
import base64
import json
import os
import re
import secrets
import subprocess
import sys
import zipfile
from collections.abc import Mapping
from pathlib import Path

from release_package import BINS, PLUGIN_STEM, ROOT

# Repository secret names. The `.p12` and `.p8` files are stored base64 encoded.
SECRETS = (
    "MACOS_CERT_APPLICATION_P12",
    "MACOS_CERT_APPLICATION_PASSWORD",
    "MACOS_CERT_INSTALLER_P12",
    "MACOS_CERT_INSTALLER_PASSWORD",
    "APPLE_API_KEY_P8",
    "APPLE_API_KEY_ID",
    "APPLE_API_ISSUER_ID",
)

# Settings `setup` hands to the later steps through GITHUB_ENV. None is a secret value.
APP_IDENTITY = "MACOS_SIGN_APP_IDENTITY"
INSTALLER_IDENTITY = "MACOS_SIGN_INSTALLER_IDENTITY"
KEYCHAIN = "MACOS_SIGN_KEYCHAIN"
KEY_PATH = "APPLE_API_KEY_PATH"

KEYCHAIN_NAME = "nd-signing.keychain-db"
KEY_NAME = "nd-notary-key.p8"
# ASSUMED: notarization usually takes minutes; the job's own timeout is the backstop. Confirm
# from the step duration of the first signed release.
NOTARY_TIMEOUT = "20m"


def run(cmd: list[str], *, check: bool = True) -> str:
    """Run `cmd` and return stdout. The error names the program only: arguments hold passwords."""
    result = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if check and result.returncode != 0:
        raise RuntimeError(
            f"{' '.join(cmd[:2])} failed ({result.returncode}): {result.stderr.strip()}"
        )
    return result.stdout


def configured(env: Mapping[str, str]) -> bool:
    """True with every secret, False with none; some but not all is a mistake worth failing on."""
    missing = [name for name in SECRETS if not env.get(name)]
    if len(missing) == len(SECRETS):
        return False
    if missing:
        raise ValueError(f"macOS signing is half configured; missing secrets: {', '.join(missing)}")
    return True


def find_identity(listing: str, kind: str) -> str:
    """Name of the `kind` certificate in `security find-identity` output."""
    match = re.search(rf'"({re.escape(kind)}: [^"]+)"', listing)
    if not match:
        raise ValueError(f"no '{kind}' identity with its private key in the .p12")
    return match.group(1)


def setup(env: Mapping[str, str]) -> bool:
    """Create the keychain and export the settings; False (and no change) without secrets."""
    if not configured(env):
        print("macos_sign: no signing secrets, the macOS build stays unsigned")
        return False
    temp = Path(env["RUNNER_TEMP"])
    keychain = str(temp / KEYCHAIN_NAME)
    password = secrets.token_hex(24)
    run(["security", "create-keychain", "-p", password, keychain])
    run(["security", "set-keychain-settings", "-lut", "7200", keychain])
    run(["security", "unlock-keychain", "-p", password, keychain])
    for kind in ("APPLICATION", "INSTALLER"):
        p12 = temp / f"nd-{kind.lower()}.p12"
        p12.write_bytes(base64.b64decode(env[f"MACOS_CERT_{kind}_P12"]))
        try:
            run(
                ["security", "import", str(p12), "-k", keychain, "-f", "pkcs12"]
                + ["-P", env[f"MACOS_CERT_{kind}_PASSWORD"]]
                + ["-T", "/usr/bin/codesign", "-T", "/usr/bin/productbuild"]
            )
        finally:
            p12.unlink()
    run(
        ["security", "set-key-partition-list", "-S", "apple-tool:,apple:,codesign:"]
        + ["-s", "-k", password, keychain]
    )
    # codesign only finds identities of keychains in the search list.
    listed = [line.strip().strip('"') for line in run(["security", "list-keychains"]).splitlines()]
    run(["security", "list-keychains", "-d", "user", "-s", keychain, *filter(None, listed)])
    identities = run(["security", "find-identity", "-v", keychain])
    key_path = temp / KEY_NAME
    key_path.write_bytes(base64.b64decode(env["APPLE_API_KEY_P8"]))
    key_path.chmod(0o600)
    settings = {
        APP_IDENTITY: find_identity(identities, "Developer ID Application"),
        INSTALLER_IDENTITY: find_identity(identities, "Developer ID Installer"),
        KEYCHAIN: keychain,
        KEY_PATH: str(key_path),
    }
    with open(env["GITHUB_ENV"], "a", encoding="utf-8") as handle:
        handle.writelines(f"{name}={value}\n" for name, value in settings.items())
    with open(env["GITHUB_OUTPUT"], "a", encoding="utf-8") as handle:
        handle.write("signed=true\n")
    return True


def cleanup(env: Mapping[str, str]) -> None:
    temp = Path(env["RUNNER_TEMP"])
    if (temp / KEYCHAIN_NAME).exists():
        run(["security", "delete-keychain", str(temp / KEYCHAIN_NAME)], check=False)
    (temp / KEY_NAME).unlink(missing_ok=True)


def _codesign(path: Path, *options: str) -> None:
    identity = os.environ.get(APP_IDENTITY)
    if not identity:
        return
    keychain = os.environ[KEYCHAIN]
    run(
        ["codesign", "--force", "--timestamp", *options]
        + ["--keychain", keychain, "--sign", identity, str(path)]
    )
    run(["codesign", "--verify", "--strict", str(path)])


def sign_code(path: Path) -> None:
    """Sign a program or bundle with the hardened runtime, which notarization requires.

    No entitlements: the shipped crates do not enable a JIT (`sb-native`) and record no audio.
    """
    _codesign(path, "--options", "runtime")


def sign_disk_image(path: Path) -> None:
    _codesign(path)


def installer_sign_args() -> list[str]:
    """Extra `productbuild` arguments; empty when unsigned."""
    identity = os.environ.get(INSTALLER_IDENTITY)
    if not identity:
        return []
    return ["--sign", identity, "--keychain", os.environ[KEYCHAIN], "--timestamp"]


def notarize(path: Path) -> None:
    """Submit to Apple and wait; anything but `Accepted` fails with Apple's log."""
    if not os.environ.get(APP_IDENTITY):
        return
    auth = ["--key", os.environ[KEY_PATH], "--key-id", os.environ["APPLE_API_KEY_ID"]]
    auth += ["--issuer", os.environ["APPLE_API_ISSUER_ID"]]
    out = run(
        ["xcrun", "notarytool", "submit", str(path), *auth]
        + ["--wait", "--timeout", NOTARY_TIMEOUT, "--output-format", "json"]
    )
    result = json.loads(out)
    if result.get("status") != "Accepted":
        log = run(["xcrun", "notarytool", "log", result.get("id", ""), *auth], check=False)
        raise RuntimeError(f"notarization of {path.name}: {result.get('status')}\n{log}")
    print(f"macos_sign: {path.name} notarized")


def notarize_and_staple(path: Path) -> None:
    """For `.dmg` and `.pkg`: notarize, then attach the ticket so it verifies offline."""
    if not os.environ.get(APP_IDENTITY):
        return
    notarize(path)
    run(["xcrun", "stapler", "staple", str(path)])


def sign_binaries(triple: str, root: Path = ROOT, target_dir: Path | None = None) -> None:
    """Sign what `release_package.py` and the installers copy out of `target/`.

    Programs and bundles cannot be stapled, so one zip of all of them is notarized: the ticket
    covers the files of the `.tar.gz`, and Gatekeeper fetches it online.
    """
    target_dir = target_dir or root / "target"
    bundled = target_dir / "bundled"
    paths = [target_dir / triple / "release" / name for name in BINS]
    paths += [bundled / f"{PLUGIN_STEM}.clap", bundled / f"{PLUGIN_STEM}.vst3"]
    for path in paths:
        sign_code(path)
    archive = target_dir / "notarize.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as zf:
        for path in paths:
            files = [path] if path.is_file() else sorted(p for p in path.rglob("*") if p.is_file())
            for file in files:
                zf.write(file, file.relative_to(path.parent).as_posix())
    notarize(archive)
    archive.unlink()


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("command", choices=("setup", "binaries", "cleanup"))
    parser.add_argument("--target", default="aarch64-apple-darwin")
    args = parser.parse_args(argv)
    try:
        if args.command == "setup":
            setup(os.environ)
        elif args.command == "binaries":
            if not os.environ.get(APP_IDENTITY):
                raise ValueError("run `macos_sign.py setup` first")
            sign_binaries(args.target)
        else:
            cleanup(os.environ)
    except (ValueError, RuntimeError) as err:
        print(f"macos_sign: {err}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
