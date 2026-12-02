# SPDX-License-Identifier: AGPL-3.0-or-later
# Dry-run of the `CI required checks` step of ci.yml against fixture job data.
# Usage: python3 -I harness.py <ci.yml> <case.json> -> prints the step's output and exit code.
import json, os, subprocess, sys, tempfile, yaml
wf = yaml.safe_load(open(sys.argv[1]))
step = next(s for s in wf["jobs"]["required"]["steps"] if s.get("name") == "Check the required jobs")
case = json.load(open(sys.argv[2]))
d = tempfile.mkdtemp()
pages = case.get("pages", [case.get("jobs", [])])
for i, p in enumerate(pages, 1):
    json.dump({"total_count": sum(len(x) for x in pages), "jobs": p}, open(f"{d}/jobs-{i}.json", "w"))
json.dump({"jobs": []}, open(f"{d}/empty-jobs.json", "w")); json.dump([], open(f"{d}/empty-ann.json", "w"))
for jid, anns in case.get("annotations", {}).items():
    json.dump(anns, open(f"{d}/ann-{jid}.json", "w"))
stub = f'''
gh() {{
  [ "$1" = api ] || return 2
  local url=$2 filter=.
  [ "$3" = --jq ] && filter=$4
  echo "gh api $url" >> {d}/calls
  [ -n "${{GH_FAIL:-}}" ] && return 1
  case "$url" in
    */actions/runs/*/jobs*) local p=${{url##*page=}}; local f={d}/jobs-$p.json
      [ -f "$f" ] || f={d}/empty-jobs.json; jq -r "$filter" "$f" ;;
    */check-runs/*/annotations*) local id=${{url#*check-runs/}}; id=${{id%%/*}}
      local f={d}/ann-$id.json; [ -f "$f" ] || f={d}/empty-ann.json; jq -r "$filter" "$f" ;;
    *) return 1 ;;
  esac
}}
'''
env = dict(os.environ, NEEDS=json.dumps(case["needs"]), EVENT=case.get("event", "pull_request"),
           DRAFT="true" if case.get("draft") else "false", GH_TOKEN="x", REPO="o/r", RUN_ID="1",
           GITHUB_STEP_SUMMARY=f"{d}/summary", GH_FAIL="1" if case.get("gh_fail") else "")
r = subprocess.run(["bash", "-c", stub + "\n" + step["run"]], env=env, capture_output=True, text=True)
calls = open(f"{d}/calls").read().count("\n") if os.path.exists(f"{d}/calls") else 0
print(r.stdout + r.stderr, end="")
print(f"exit={r.returncode} api_calls={calls}")
