# GitHub Issues

Track work in [GenrikhFetischev/flat-rpc](https://github.com/GenrikhFetischev/flat-rpc/issues).
Use `gh repo view --json nameWithOwner` to verify the target before the first write.
Keep design specs in `docs/specs/` and link to them from related issues.

- Fetch a ticket with `gh issue view NUMBER --json number,title,body,labels,comments`.
- Find open work with `gh issue list --state open`. Use `--label` to filter by triage role.
- When asked to publish a spec or ticket, use `gh issue create --title "..." --body-file FILE`.
- Use native GitHub sub-issues to group tickets under a parent. Use native blocking dependencies for prerequisites. If unavailable, record `Part of #123` and `Blocked by: #456` in the issue body.
- Start a ticket only when all blockers are closed. Check open blockers with `gh api repos/GenrikhFetischev/flat-rpc/issues/NUMBER --jq .issue_dependencies_summary.blocked_by`.
- Apply labels with `gh issue edit NUMBER --add-label LABEL`. Remove obsolete labels with `--remove-label`.
- When closing a ticket, explain the resolution with `gh issue comment` before using `gh issue close`.

**PRs as a request surface: no.** Keep external pull requests out of the issue triage queue.
