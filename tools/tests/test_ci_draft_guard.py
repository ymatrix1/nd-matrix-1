"""A draft pull request runs no job of ci.yml, and `CI result` does not report on it (D1842)."""

import pathlib
import re

CI_YML = pathlib.Path(__file__).resolve().parents[2] / ".github" / "workflows" / "ci.yml"
NOT_DRAFT = "!github.event.pull_request.draft"


def jobs() -> dict[str, str]:
    body = CI_YML.read_text(encoding="utf-8").split("\njobs:\n", 1)[1]
    parts = re.split(r"(?m)^  ([a-z0-9_-]+):\n", body)
    return dict(zip(parts[1::2], parts[2::2], strict=True))


def condition(job: str) -> str:
    found = re.search(r"(?m)^    if: (.*)$", job)
    return found.group(1) if found else ""


def test_every_job_is_skipped_on_a_draft():
    for name, job in jobs().items():
        cond = condition(job)
        # A job that needs `changes` is skipped with it, unless a status function overrides that.
        inherits = re.search(r"(?m)^    needs: changes$", job) and not re.search(
            r"always\(|cancelled\(|failure\(|success\(", cond
        )
        assert inherits or NOT_DRAFT in cond, name


def test_ci_result_does_not_report_on_a_draft():
    cond = condition(jobs()["ci-result"])
    assert cond == f"always() && (github.event_name != 'pull_request' || {NOT_DRAFT})"


def test_leaving_and_entering_draft_trigger_the_workflow():
    text = CI_YML.read_text(encoding="utf-8")
    types = re.search(r"(?m)^    types: \[(.*)\]$", text).group(1).split(", ")
    assert {"opened", "synchronize", "reopened"} <= set(types)
    assert {"ready_for_review", "converted_to_draft"} <= set(types)
