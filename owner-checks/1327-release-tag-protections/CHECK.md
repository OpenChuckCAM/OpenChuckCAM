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
- The deployment tag pattern does not appear there. **It is the main thing left to check.**

## What to do

1. Open [Settings, Environments](https://github.com/OpenChuckCAM/OpenChuckCAM/settings/environments) and choose **`crates-io`**. Compare it with this table:

   | Setting | Expected |
   | --- | --- |
   | Required reviewers | ticked, with `paulhampson` and nobody unexpected |
   | Prevent self-review | off (you start the run and approve it) |
   | Allow administrators to bypass configured protection rules | off |
   | Deployment branches and tags | **Selected branches and tags**, with one rule: type **Tag**, pattern `lib-v*`; no branch rule |

2. Open [Settings, Rules, Rulesets](https://github.com/OpenChuckCAM/OpenChuckCAM/settings/rules), choose **Release Tags**, and confirm that it is still **Active** and matches the first table.
3. Open [Settings, Collaborators and teams](https://github.com/OpenChuckCAM/OpenChuckCAM/settings/access) and confirm that only you have the **Admin** role. Every admin can bypass the ruleset. Organisation owners are admins too, so also look at the [organisation's people](https://github.com/orgs/OpenChuckCAM/people).

If you prefer the command line, and `gh` is signed in as you, these read the same settings as steps 1 and 2:

```sh
gh api repos/OpenChuckCAM/OpenChuckCAM/environments/crates-io
gh api repos/OpenChuckCAM/OpenChuckCAM/environments/crates-io/deployment-branch-policies --jq '.branch_policies[] | "\(.type) \(.name)"'
gh api repos/OpenChuckCAM/OpenChuckCAM/rulesets/26761004 --jq '.enforcement, .conditions.ref_name.include, [.rules[].type], .bypass_actors'
```

The second should print one line, `tag lib-v*`.

## Pass or fail

**Pass:** all three steps match. **Fail:** anything differs. Do not push a release tag until it is put right with the steps in [releasing.md](../../docs/releasing.md) (*Once: set up the credential*, step 4, for the environment; *Protect the release tags* for the ruleset).

## What to report

On #1327: pass or fail for each step, the date, and anything that differed. Then add this row to the 2026.2 verification report (#1336), with the date and result filled in, and close #1327:

```markdown
| Release tag and crates.io protections (OI-305) | <pass or fail>, checked by the project owner on <date>: the *Release Tags* ruleset is active on `lib-v*` and `app-v*`; the `crates-io` environment requires a reviewer and accepts only `lib-v*` tags; <who> has the Admin role. |
```
