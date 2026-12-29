"""macOS signing is inactive without the secrets and complete with them."""

import base64
import json
import re
import sys
import zipfile
from pathlib import Path

import macos_sign as ms
import pytest
import release_installers as ri
from test_release_package import MAC, make_tree

ROOT = Path(__file__).resolve().parents[2]
RELEASE = (ROOT / ".github" / "workflows" / "release.yml").read_text(encoding="utf-8")
LISTING = """  1) AAAA "Developer ID Application: Jane Doe (TEAM123456)"
  2) BBBB "Developer ID Installer: Jane Doe (TEAM123456)"
     2 valid identities found
"""


@pytest.fixture(autouse=True)
def unsigned(monkeypatch):
    for name in (ms.APP_IDENTITY, ms.INSTALLER_IDENTITY, ms.KEYCHAIN, ms.KEY_PATH):
        monkeypatch.delenv(name, raising=False)


class Calls(list):
    """The recorded commands; `status` is Apple's notarization verdict."""

    status = "Accepted"


@pytest.fixture
def calls(monkeypatch):
    """Record the commands instead of running them."""
    recorded = Calls()

    def fake(cmd, **_):
        recorded.append(cmd)
        if cmd[:2] == ["security", "find-identity"]:
            return LISTING
        if cmd[:3] == ["xcrun", "notarytool", "submit"]:
            return json.dumps({"id": "u-1", "status": recorded.status})
        if cmd[0] in ("hdiutil", "productbuild"):
            out = next(a for a in reversed(cmd) if a.endswith((".dmg", ".pkg")))
            Path(out).write_bytes(b"image")
        return ""

    monkeypatch.setattr(ms, "run", fake)
    monkeypatch.setattr(ri.subprocess, "run", fake)
    return recorded


def sign_env(monkeypatch):
    monkeypatch.setenv(ms.APP_IDENTITY, "Developer ID Application: J")
    monkeypatch.setenv(ms.INSTALLER_IDENTITY, "Developer ID Installer: J")
    monkeypatch.setenv(ms.KEYCHAIN, "kc")
    monkeypatch.setenv(ms.KEY_PATH, "key.p8")
    monkeypatch.setenv("APPLE_API_KEY_ID", "kid")
    monkeypatch.setenv("APPLE_API_ISSUER_ID", "iss")


def secrets_env(tmp_path):
    env = {name: base64.b64encode(name.encode()).decode() for name in ms.SECRETS}
    env |= {"RUNNER_TEMP": str(tmp_path), "GITHUB_ENV": str(tmp_path / "env")}
    env["GITHUB_OUTPUT"] = str(tmp_path / "out")
    return env


def test_no_secrets_means_no_change(tmp_path, calls):
    env = {name: "" for name in ms.SECRETS}
    assert ms.setup(env) is False
    ms.sign_code(tmp_path / "x")
    ms.sign_disk_image(tmp_path / "x")
    ms.notarize(tmp_path / "x")
    ms.notarize_and_staple(tmp_path / "x")
    assert ms.installer_sign_args() == []
    assert calls == []


def test_some_secrets_is_an_error():
    with pytest.raises(ValueError, match="APPLE_API_ISSUER_ID"):
        ms.configured({name: "x" for name in ms.SECRETS[:-1]})


def test_setup_exports_identities_and_keeps_no_certificate(tmp_path, calls):
    assert ms.setup(secrets_env(tmp_path)) is True
    exported = (tmp_path / "env").read_text()
    assert "MACOS_SIGN_APP_IDENTITY=Developer ID Application: Jane Doe (TEAM123456)\n" in exported
    assert "MACOS_SIGN_INSTALLER_IDENTITY=Developer ID Installer: Jane" in exported
    assert (tmp_path / "out").read_text() == "signed=true\n"
    assert not list(tmp_path.glob("*.p12"))
    assert (tmp_path / ms.KEY_NAME).read_bytes() == b"APPLE_API_KEY_P8"
    ms.cleanup({"RUNNER_TEMP": str(tmp_path)})
    assert not (tmp_path / ms.KEY_NAME).exists()


def test_run_errors_do_not_repeat_the_arguments():
    with pytest.raises(RuntimeError) as err:
        ms.run([sys.executable, "-c", "raise SystemExit(3)", "hunter2"])
    assert "hunter2" not in str(err.value)


def test_missing_identity_is_named():
    with pytest.raises(ValueError, match="Developer ID Installer"):
        ms.find_identity('"Developer ID Application: J"', "Developer ID Installer")


def test_binaries_are_signed_hardened_and_notarized_together(tmp_path, calls, monkeypatch):
    root = make_tree(tmp_path, MAC)
    sign_env(monkeypatch)
    zipped: list[str] = []
    real_notarize = ms.notarize

    def spy(path):
        with zipfile.ZipFile(path) as zf:
            zipped.extend(zf.namelist())
        real_notarize(path)

    monkeypatch.setattr(ms, "notarize", spy)
    ms.sign_binaries(MAC.triple, root)
    signed = [c for c in calls if c[0] == "codesign" and "--sign" in c]
    assert [Path(c[-1]).name for c in signed] == [*ms.BINS, "nd-matrix-1.clap", "nd-matrix-1.vst3"]
    assert all("runtime" in c and "--timestamp" in c for c in signed)
    assert set(ms.BINS) <= set(zipped)
    assert "nd-matrix-1.vst3/Contents/MacOS/nd-matrix-1" in zipped


def test_rejected_notarization_fails_with_the_log(tmp_path, calls, monkeypatch):
    sign_env(monkeypatch)
    calls.status = "Invalid"
    with pytest.raises(RuntimeError, match="Invalid"):
        ms.notarize(tmp_path / "x.zip")
    assert calls[-1][:3] == ["xcrun", "notarytool", "log"]


@pytest.mark.parametrize("build", [ri.build_macos_dmg, ri.build_macos_pkg])
def test_installers_are_signed_notarized_and_hashed_last(tmp_path, calls, monkeypatch, build):
    monkeypatch.setattr(Path, "symlink_to", lambda *_: None)
    root = make_tree(tmp_path, MAC)
    sign_env(monkeypatch)
    order: list[str] = []
    monkeypatch.setattr(ri, "write_sha256", lambda _: order.append(calls[-1][1]))
    build("v1.2.3", tmp_path / "out", tmp_path / "work", root=root)
    assert order == ["stapler"]
    assert any(c[0] == "codesign" and c[-1].endswith(".app") for c in calls)
    if build is ri.build_macos_pkg:
        assert "--sign" in next(c for c in calls if c[0] == "productbuild")


@pytest.mark.parametrize("build", [ri.build_macos_dmg, ri.build_macos_pkg])
def test_unsigned_installers_run_no_signing_command(tmp_path, calls, monkeypatch, build):
    monkeypatch.setattr(Path, "symlink_to", lambda *_: None)
    root = make_tree(tmp_path, MAC)
    build("v1.2.3", tmp_path / "out", tmp_path / "work", root=root)
    assert {c[0] for c in calls} <= {"hdiutil", "pkgbuild", "productbuild"}
    assert not any("--sign" in c for c in calls)


def test_workflow_passes_every_secret_to_setup_and_only_after_the_builds():
    for name in ms.SECRETS:
        assert f"{name}: ${{{{ secrets.{name} }}}}" in RELEASE
    used = re.findall(r"secrets\.(\w+)", RELEASE)
    assert set(used) == set(ms.SECRETS)
    assert RELEASE.index("cargo xtask bundle") < RELEASE.index("secrets.")
    assert RELEASE.index("macos_sign.py binaries") < RELEASE.index('release_package.py "${args')
    assert "macos_sign.py cleanup" in RELEASE


def test_shipped_crates_do_not_enable_the_jit():
    """Signing uses no entitlements; a shipped JIT would crash under the hardened runtime."""
    for crate in ("nord-core", "nord-gui", "nord-plugin"):
        assert "sb-native" not in (ROOT / "crates" / crate / "Cargo.toml").read_text()
