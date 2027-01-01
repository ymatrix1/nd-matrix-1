"""release.yml keeps a release a draft until its assets are uploaded and verified."""

import os
import shutil
import subprocess
import sys
import textwrap
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
RELEASE = (ROOT / ".github" / "workflows" / "release.yml").read_text(encoding="utf-8")


def job(name: str) -> str:
    """The YAML of job `name`, up to the next job."""
    body = RELEASE.split(f"\n  {name}:\n", 1)[1]
    lines = []
    for line in body.splitlines():
        if line.startswith("  ") and not line.startswith("   ") and line.endswith(":"):
            break
        lines.append(line)
    return "\n".join(lines)


def script(step: str) -> str:
    block = RELEASE.split(f"- name: {step}\n", 1)[1].split("run: |\n", 1)[1]
    lines = []
    for line in block.splitlines():
        if line and not line.startswith("          "):
            break
        lines.append(line)
    return textwrap.dedent("\n".join(lines))


def run_with_gh(tmp_path: Path, body: str, gh: str) -> tuple[int, list[str]]:
    """Run `body` with a stub `gh` whose shell code is `gh`; return the status and the calls."""
    stubs = tmp_path / "stubs"
    stubs.mkdir()
    stub = stubs / "gh"
    stub.write_text(f'#!/bin/sh\necho "$@" >> "{tmp_path}/calls"\n{gh}\n', encoding="utf-8")
    stub.chmod(0o755)
    env = {
        **os.environ,
        "PATH": f"{stubs}{os.pathsep}{os.environ['PATH']}",
        "TAG": "v9.9.9",
        "GH_REPO": "o/r",
    }
    result = subprocess.run([shutil.which("bash"), "-c", body], env=env, cwd=tmp_path, check=False)
    calls = tmp_path / "calls"
    return result.returncode, calls.read_text().splitlines() if calls.exists() else []


def test_assets_go_to_a_draft_and_it_is_published_only_after_the_check():
    assert "draft: true" in job("publish")
    last = job("verify-and-publish")
    assert "needs: [plan, publish]" in last
    check = last.index("sha256sum -c SHA256SUMS.txt")
    assert check < last.index("exit $missing") < last.index("draft=false")
    assert RELEASE.count("draft=false") == 1


@pytest.mark.skipif(sys.platform == "win32", reason="runs the step with a POSIX shell script stub")
@pytest.mark.parametrize(
    ("view", "drafted", "status"),
    [
        ("echo false", True, 0),  # created by hand: public, no assets
        ("echo false; echo nd-matrix-1_9.9.9_amd64.deb", True, 0),  # half uploaded
        ("echo false; echo SHA256SUMS.txt", False, 0),  # complete: stays up
        ("echo true", False, 0),
        ("echo 'release not found' >&2; exit 1", False, 0),
        ("echo 'HTTP 502' >&2; exit 1", False, 1),
    ],
)
def test_hold_drafts_only_a_public_release_without_checksums(tmp_path, view, drafted, status):
    gh = f'if [ "$2" = view ]; then {view}; fi'
    code, calls = run_with_gh(
        tmp_path, script("Draft a published release that has no checksum list yet"), gh
    )
    assert code == status
    assert ("release edit v9.9.9 --draft=true" in calls) == drafted


def test_the_upload_holds_the_release_again_right_before_it():
    """A release created by hand during the build would stay public while assets upload."""
    publish = job("publish")
    again = "Hold again, for a release created by hand during the build"
    assert publish.index(again) < publish.index("uses: softprops/action-gh-release")
    assert script(again) == script("Draft a published release that has no checksum list yet")


@pytest.mark.skipif(sys.platform == "win32", reason="runs the step with a POSIX shell script stub")
def test_publishing_leaves_latest_to_the_version_number(tmp_path):
    gh = 'if [ "$2" = view ]; then echo 42; fi'
    code, calls = run_with_gh(tmp_path, script("Publish the verified release"), gh)
    assert code == 0
    assert calls[-1] == (
        "api -X PATCH repos/o/r/releases/42 -F draft=false -f make_latest=legacy --silent"
    )


def test_the_update_file_is_built_and_uploaded():
    assert "desktop-file-utils zsync;" in job("build")
    assert "dist/*.zsync" in job("build")
    publish = job("publish")
    upload = publish.index("Upload the AppImage update file")
    assert publish.index("uses: softprops/action-gh-release") < upload


@pytest.mark.skipif(sys.platform == "win32", reason="runs the step with a POSIX shell script stub")
@pytest.mark.parametrize(("built", "uploaded"), [(True, True), (False, False)])
def test_only_an_existing_update_file_is_uploaded(tmp_path, built, uploaded):
    (tmp_path / "artifacts").mkdir()
    if built:
        (tmp_path / "artifacts" / "a.AppImage.zsync").write_bytes(b"z")
    code, calls = run_with_gh(tmp_path, script("Upload the AppImage update file"), "")
    assert code == 0
    want = ["release upload v9.9.9 artifacts/a.AppImage.zsync --clobber"]
    assert calls == (want if uploaded else [])


@pytest.mark.skipif(sys.platform == "win32", reason="runs the step with a POSIX shell script stub")
@pytest.mark.parametrize(
    ("info", "zsync", "ok"),
    [
        ("gh-releases-zsync|o|r", True, True),
        ("gh-releases-zsync|o|r", False, False),
        ("", False, True),
    ],
)
def test_an_appimage_with_update_information_needs_its_zsync(tmp_path, info, zsync, ok):
    step = script("Download every asset of the draft, check checksums and asset list")
    check = step[step.index("missing=0") :]
    loop = check[check.index("for image in") :]
    image = tmp_path / "a.AppImage"
    image.write_text(f"#!/bin/sh\necho '{info}'\n", encoding="utf-8")
    if zsync:
        (tmp_path / "a.AppImage.zsync").write_bytes(b"z")
    code, _ = run_with_gh(tmp_path, "set -euo pipefail\nmissing=0\n" + loop, "")
    assert (code == 0) == ok
