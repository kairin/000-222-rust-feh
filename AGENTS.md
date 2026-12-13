# rust-feh agent instructions

<!-- SPECKIT START -->
For additional context about technologies to be used, project structure,
shell commands, and other important information, read the current plan
at specs/021-dup-scan-progress/plan.md
<!-- SPECKIT END -->

## Current status

Feature `021-dup-scan-progress` adds live two-pass duplicate scan progress, truthful cancellation, and stale-file checks before quarantine. It builds on feature 020 and the feature 019 browser-first UX baseline ([plan](specs/019-browser-first-ux/plan.md), [scope](specs/019-browser-first-ux/spec.md)). See [spec](specs/021-dup-scan-progress/spec.md), [plan](specs/021-dup-scan-progress/plan.md), [tasks](specs/021-dup-scan-progress/tasks.md), and [validation](specs/021-dup-scan-progress/validation-results.md). Draft specs `022` to `024` list the next planned features. The UX architecture authority remains [docs/UI-UX-REDESIGN.md](docs/UI-UX-REDESIGN.md).
For shipped outcomes and retained historical evidence, read [docs/PROJECT-HISTORY.md](docs/PROJECT-HISTORY.md).

Feature-specific Spec Kit templates and workflows remain available when creating an
authorized feature. Historical feature plans are not current product requirements.
Branch naming, never-delete, commit/push and test rules route from [.agents/ROUTING.md](.agents/ROUTING.md).

## Git identity

Commit as `Mister K <678459+kairin@users.noreply.github.com>`. This is the
public GitHub name and the GitHub noreply email. Do not commit with another
name or with a personal email address. Check with `git config user.name` and
`git config user.email` before you commit.
