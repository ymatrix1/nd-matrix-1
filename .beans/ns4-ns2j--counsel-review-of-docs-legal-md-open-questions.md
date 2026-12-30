---
# ns4-ns2j
title: 'Counsel review of docs/LEGAL.md open questions'
status: todo
type: task
priority: low
created_at: 2026-11-23T16:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-9wq1
---

## Context
**Deferred / optional ($0 legal budget):** Paid counsel is not planned while the project remains a free, non-commercial hobby/research effort. Revisit only if the project ever commercializes or receives a formal legal notice.

docs/LEGAL.md section 8 lists open questions: vendor updater and website terms, US 17 USC 1201(f), EU Directive 2009/24/EC Art. 6, jurisdiction, history rewrite sufficiency, protectability of class B/C tables, PolyForm interaction, patents (no search done), AppImage runtime licenses. Earlier commits declared `MIT OR Apache-2.0` in Cargo metadata with no LICENSE file (D231): could anyone claim a permissive grant from them?

## Higher Goal
An IP lawyer has reviewed the project's legal posture before wider public distribution.

## Acceptance Criteria
- [ ] Counsel engaged (jurisdiction chosen by the owner)
- [ ] Each section 8 question answered or accepted as a known risk; answers recorded in docs/LEGAL.md (without privileged detail)
- [ ] Wording of the musician permission and trademark policy reviewed
- [ ] Patent search decision made

## Out of Scope
Litigation.

2026-12-26 sweep: left: all criteria. Deferred under the $0 legal budget; the owner decides whether to engage counsel.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: owner.** Owner decides whether to engage counsel.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. Counsel not engaged.
