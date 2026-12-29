# Owner check for #1327: the release tag and crates.io protections are still active

**For:** the project owner, in the repository's settings on GitHub. **Time:** 5 minutes. **Machine:** none. **When:** shortly before pushing the first `app-v` or `lib-v` tag of 2026.2, because a setting can change after it is read.

This check only reads settings. It needs no tag push and no run of the Release workflow.

## Why a check is needed

Pushing an `app-v` tag publishes the application release with no further step, and a manual run on a `lib-v` tag can publish the crates. The *Release Tags* ruleset decides who can push those tags. The `crates-io` environment decides which run may use the crates.io token, and asks for your approval first ([releasing.md, Protect the release tags](../../docs/releasing.md#protect-the-release-tags); OI-305).

## Already read, on 29 Dec 2026

**The tag ruleset matches `docs/releasing.md`.** Read through the GitHub API, [ruleset 26761004](https://github.com/OpenChuckCAM/OpenChuckCAM/rules/26761004):

| Setting | Value read | As documented |
| --- | --- | --- |
| Name, target, enforcement | *Release Tags*, tags, **active** | yes (the name differs from the guide's; it has no effect) |
| Target tags | `refs/tags/lib-v*` and `refs/tags/app-v*`; nothing excluded | yes |
| Rules | restrict creations, updates and deletions; block force pushes | yes |
| Bypass list | the Repository admin role only, always | yes |
| Last changed | 14 Nov 2026, before the 0.55.0 and 0.55.1 tags | |

**The `crates-io` environment is only partly read.** Its settings could not be opened with the access used here. What the last crates.io publish shows ([run 45901883900](https://github.com/OpenChuckCAM/OpenChuckCAM/actions/runs/45901883900), `lib-v0.55.1`, 26 to 27 Nov 2026):

- The publish job waited from 23:38 UTC on 26 Nov until 17:15 UTC on 27 Nov, and ran after `paulhampson` approved it. So a required reviewer was set then.
- The environment's record in that approval says administrators cannot bypass the rules (`can_admins_bypass: false`) and that it was last updated on 7 Nov 2026.
- The deployment tag pattern does not appear there, nor does where the crates.io token is stored. **These are the main things left to check.**

## What to do

1. Open [Settings, Environments](https://github.com/OpenChuckCAM/OpenChuckCAM/settings/environments) and choose **`crates-io`**. Compare it with this table:

   | Setting | Expected |
   | --- | --- |
   | Required reviewers | ticked, with `paulhampson` and nobody unexpected |
   | Prevent self-review | off (you start the run and approve it) |
   | Allow administrators to bypass configured protection rules | off |
   | Deployment branches and tags | **Selected branches and tags**, with one rule: type **Tag**, pattern `lib-v*`; no branch rule |

2. Open [Settings, Secrets and variables, Actions](https://github.com/OpenChuckCAM/OpenChuckCAM/settings/secrets/actions) and look for **`CARGO_REGISTRY_TOKEN`**. It must be listed under the environment secrets, for `crates-io`, and must **not** be listed under the repository secrets or the organisation secrets. The release would also work with a repository secret, but then a job on any branch could read the token with no approval and no `lib-v*` tag, and step 1 would protect nothing.
3. Open [Settings, Rules, Rulesets](https://github.com/OpenChuckCAM/OpenChuckCAM/settings/rules), choose **Release Tags**, and confirm that it is still **Active** and matches the first table, with no excluded tags.
4. Open [Settings, Collaborators and teams](https://github.com/OpenChuckCAM/OpenChuckCAM/settings/access) and confirm that only you have the **Admin** role. Every admin can bypass the ruleset. Organisation owners are admins too, so also look at the [organisation's people](https://github.com/orgs/OpenChuckCAM/people).

If you prefer the command line, and `gh` is signed in as you, these read the same settings as steps 1 to 3 (they print the names of secrets, never their values):

```sh
gh api repos/OpenChuckCAM/OpenChuckCAM/environments/crates-io
gh api repos/OpenChuckCAM/OpenChuckCAM/environments/crates-io/deployment-branch-policies --jq '.branch_policies[] | "\(.type) \(.name)"'
gh api repos/OpenChuckCAM/OpenChuckCAM/environments/crates-io/secrets --jq '[.secrets[].name]'
gh api repos/OpenChuckCAM/OpenChuckCAM/actions/secrets --jq '[.secrets[].name]'
gh api repos/OpenChuckCAM/OpenChuckCAM/actions/organization-secrets --jq '[.secrets[].name]'
gh api repos/OpenChuckCAM/OpenChuckCAM/rulesets/26761004 --jq '.enforcement, .conditions.ref_name.include, .conditions.ref_name.exclude, [.rules[].type], .bypass_actors'
```

Expected:

- The second prints one line, `tag lib-v*`.
- The third lists `CARGO_REGISTRY_TOKEN`; the fourth and fifth do not.
- The last prints `active`, the two include patterns, an empty list `[]` (nothing excluded), the four rules and the one bypass role.

## Pass or fail

**Pass:** all four steps match. **Fail:** anything differs, including a `CARGO_REGISTRY_TOKEN` stored for the repository or the organisation. Do not push a release tag until it is put right with the steps in [releasing.md](../../docs/releasing.md): *Once: set up the credential*, step 3 for the token and step 4 for the environment; *Protect the release tags* for the ruleset. If the token was stored outside the environment, delete that copy once the environment has its own.

## What to report

**If any step fails:** say on #1327 which step failed, the date and what differed. Leave #1327 open and add nothing to the verification report. After the fix, run all four steps again.

**If all four steps pass:** say so on #1327 with the date, add this row to the 2026.2 verification report (#1336), and close #1327. The row is for a pass only:

```markdown
| Release tag and crates.io protections (OI-305) | Pass, checked by the project owner on <date>: the *Release Tags* ruleset is active on `lib-v*` and `app-v*` with nothing excluded; the `crates-io` environment requires a reviewer and accepts only `lib-v*` tags; `CARGO_REGISTRY_TOKEN` is a secret of that environment only; only the project owner has the Admin role. |
```
