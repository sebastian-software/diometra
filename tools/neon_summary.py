"""Audit completed paired Neon reviews offline. Count evidence, not design quality."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct

MODEL = "gemini-4-neon"


def read(path):
    return json.loads(path.read_text())


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def trial(folder, skill, url):
    run = read(folder / "run.json")
    if (not run.get("answer") or run["url"] != url or run["skillHash"] != skill
            or not run["turns"] or any(t["version"] != MODEL for t in run["turns"])):
        raise ValueError(f"Incomplete or mismatched trial in {folder}")
    budget = re.search(r"up to (\d+) tool calls", run["system"])
    if not budget or len(run["events"]) > int(budget[1]):
        raise ValueError(f"Unknown or exceeded tool budget in {folder}")
    events = run["events"]
    suggested = {}
    pattern_reports = replays = chosen = relations = 0
    families = exceptions = siblings = overflow = traced = 0
    linked_refs, linked_rows, measured_rows = set(), set(), set()
    row_reads = batches_complete = batches_paged = batches_compact = named_pairs = 0
    followed = 0
    widths = set()
    keyboard = False
    comparisons = set()
    batches = releases = released = recaptures = 0
    boundaries = component_reads = observations = 0
    multi_groups = multi_points = isolated_paths = changed = full_images = 0
    for event in events:
        if event["error"]:
            continue
        for image in event.get("images", []):
            path = folder / image["file"]
            if digest(path) != image["hash"]:
                raise ValueError(f"Image changed: {path}")
            if not image.get("oversize"):
                widths.add(struct.unpack(">II", path.read_bytes()[16:24]))
        # Only count JSON evidence the client received in full.
        if event["truncated"]:
            continue
        data = read(folder / event["file"])
        tool = event["name"]
        if data.get("keyboard", {}).get("attempted", 0) or (tool == "tab_order" and data.get("attempted", 0)):
            keyboard = True
        if data.get("keyboard", {}).get("isolation") == "separate-target":
            isolated_paths += 1
            if any("ref" in stop for stop in data["keyboard"]["stops"]):
                raise ValueError(f"Cross-target keyboard ref in {folder}")
        changed += int(data.get("restoration") == "sample-changed")
        if tool == "report" and len(event["args"].get("groups", [])) > 1:
            if set(data["groups"]) != set(event["args"]["groups"]):
                raise ValueError(f"Incomplete group batch in {folder}")
            multi_groups += 1
        if tool == "locate" and len(event["args"].get("points", [])) > 1:
            if [r["point"] for r in data["items"]] != event["args"]["points"]:
                raise ValueError(f"Incorrect locate ordering in {folder}")
            multi_points += 1
        if tool == "screenshot" and event["args"].get("fullPage") and any(
                not i.get("oversize") for i in event.get("images", [])):
            full_images += 1
        if tool in ("overview", "page_review", "boundary", "views"):
            for view in data.get("views", [data]):
                scan = view.get("overflowX", {})
                if scan.get("matchesEdge"):
                    leading = scan["items"][0]
                    if abs(leading["excess"] - view["overflowXPx"]) > .5:
                        raise ValueError(f"Inconsistent overflow candidate in {folder}")
                    overflow += 1
                    traced += int(bool(leading.get("declarations")))
        if tool in ("overview", "page_review"):
            for view in data.get("views", [data]):
                hint = view.get("breakpoints", {}).get("capture")
                if hint:
                    suggested[hint["measurementId"]] = hint["at"]
                examples = view.get("layout", {}).get("targetsCoverage", {}).get("hitMismatchExamples", [])
                relations += sum(bool(e.get("hitRelations")) for e in examples)
        if tool == "inspect" and "measurementId" in event["args"]:
            context = data["contextOf"]
            if data["source"] != "live" or any(
                    context[key] != event["args"][key] for key in ("measurementId", "row")):
                raise ValueError(f"Incorrect row context in {folder}")
            row_reads += 1
        if tool == "inspect" and 2 <= len(event["args"].get("refs", [])) <= 10:
            refs = event["args"]["refs"]
            returned = [r["ref"] for r in data["data"]["items"]]
            if returned != refs[:len(returned)] or not returned:
                raise ValueError(f"Incorrect inspection order in {folder}")
            if len(returned) == len(refs):
                batches_complete += 1
            else:
                batches_paged += 1
            if data.get("compactFields"):
                if len(returned) != len(refs) or data["details"]["id"] != data["inspectionId"]:
                    raise ValueError(f"Invalid abbreviated batch in {folder}")
                batches_compact += 1
        if tool == "inspect" and event["args"].get("atShotViewport"):
            if (data.get("source") != "live" or data.get("matchesShotViewport") is not True
                    or data["viewport"] != data["shotViewport"] or data["dpr"] != data["shotDpr"]):
                raise ValueError(f"Incorrect viewport replay in {folder}")
            replays += 1
        if tool == "report" and event["args"].get("instrument") == "document":
            pattern_reports += int(event["args"].get("group") == "patterns"
                                   or "patterns" in event["args"].get("groups", []))
            listed = data["groups"] if "groups" in event["args"] else {event["args"].get("group"): data}
            families += int("componentFamilies" in listed)
            exceptions += int("componentOutliers" in listed)
            siblings += int("styleOutliers" in listed)
            for item in listed.get("componentOutliers", {}).get("items", []):
                if item["peerCount"] < 3 or item["value"] == item["peerValue"]:
                    raise ValueError(f"Invalid component difference in {folder}")
                named_pairs += int(bool(item.get("name") and item.get("peerName")))
                for key in ("row", "peerRow"):
                    measured_rows.add((event["args"]["measurementId"], item[key]))
                for key in ("ref", "peerRef"):
                    if key in item:
                        linked_refs.add(item[key])
                for key in ("recapture", "peerRecapture"):
                    if key in item:
                        linked_rows.add((item[key]["shotId"], item[key]["liveRow"]))
        if tool in ("inspect", "compare", "crop"):
            args = event["args"]
            refs = args.get("refs", [args.get("ref")])
            followed += int(any(ref in linked_refs for ref in refs)
                            or (args.get("shotId"), args.get("liveRow")) in linked_rows
                            or (args.get("measurementId"), args.get("row")) in measured_rows)
        if tool == "boundary":
            at = event["args"]["at"]
            views = data["views"]
            images = event.get("images", [])
            expected = [at - 1, at]
            if (data["at"] != at or [v["viewport"]["width"] for v in views] != expected
                    or len({v["shotId"] for v in views}) != 2 or len(images) != 2
                    or [struct.unpack(">I", (folder / i["file"]).read_bytes()[16:20])[0]
                        for i in images] != expected):
                raise ValueError(f"Invalid boundary pair in {folder}")
            if all(not i.get("oversize") for i in images):
                boundaries += 1
                chosen += int(suggested.get(event["args"]["measurementId"]) == at)
        if tool == "observe":
            observations += int(data["observation"]["status"] == "sameNode")
        if ((tool == "report" and (event["args"].get("group") == "components"
                                  or "components" in event["args"].get("groups", [])))
                or (tool in ("inspect", "compare") and "component" in event["args"].get("fields", []))):
            component_reads += 1
        if tool == "compare":
            for item in data.get("items", [data]):
                if item["status"] == "sameNode":
                    comparisons.add((item["before"]["ref"], item["after"]["ref"]))
            if len(event["args"].get("refs", [])) > 1:
                batches += 1
        if tool == "release":
            releases += 1
            released += len(data["released"]) if isinstance(data["released"], list) else 1
        if tool == "crop" and "liveRow" in event["args"]:
            source = data["contextOf"]
            if (data["source"] != "liveRow" or source["row"] != event["args"]["liveRow"]
                    or source["shotId"] != event["args"]["shotId"] or source["shotId"] == data["shotId"]):
                raise ValueError(f"Invalid recapture in {folder}")
            recaptures += int(any(not i.get("oversize") for i in event.get("images", [])))
    return {
        "calls": len(events),
        "errors": sum(e["error"] for e in events),
        "truncated": sum(e["truncated"] for e in events),
        "bothViews": {(1280, 757), (390, 844)} <= widths,
        "keyboard": keyboard,
        "matchedPairs": len(comparisons),
        "batchCalls": batches,
        "liveRowReads": row_reads,
        "smallInspectionsComplete": batches_complete,
        "smallInspectionsPaged": batches_paged,
        "smallInspectionsCompact": batches_compact,
        "namedComponentDifferences": named_pairs,
        "recaptures": recaptures,
        "multiGroupCalls": multi_groups,
        "multiPointCalls": multi_points,
        "isolatedPaths": isolated_paths,
        "changedSamples": changed,
        "fullImages": full_images,
        "boundaryPairs": boundaries,
        "suggestedPairs": chosen,
        "patternReports": pattern_reports,
        "componentFamilyReports": families,
        "componentOutlierReports": exceptions,
        "componentEvidenceFollowUps": followed,
        "styleOutlierReports": siblings,
        "overflowEdgeMatches": overflow,
        "overflowWithDeclarations": traced,
        "matchedViewportReads": replays,
        "hitRelationExamples": relations,
        "componentQueries": component_reads,
        "matchedObservations": observations,
        "releaseCalls": releases,
        "releasedRecords": released,
        "atLimit": len(events) == int(budget[1]),
    }, (run["task"], run["system"], run["seed"])


def summarize(roots):
    if len({root.name for root in roots}) != len(roots):
        raise ValueError("Use distinct directory names for comparisons")
    sites = read(roots[0] / "sites.json")
    results = {}
    policy = None
    for root in roots:
        if read(root / "sites.json") != sites:
            raise ValueError(f"Sites changed in {root}")
        skill = digest(root / "SKILL.md")
        rows = {}
        for site, url in sites.items():
            feedback = read(root / "feedback" / (site + ".json"))
            if (feedback["version"] != MODEL or feedback["skillHash"] != skill
                    or feedback["site"] != site or not feedback["answer"]):
                raise ValueError(f"Missing or mismatched interview for {site} in {root}")
            for arm in ("review", "full"):
                row, settings = trial(root / arm / "runs" / (site + "-skill"), skill, url)
                if policy is not None and settings != policy:
                    raise ValueError(f"Changed task, policy or seed in {root}")
                policy = settings
                rows[f"{site}-{arm}"] = row
        results[root.name] = {
            "trials": rows,
            "totals": {key: sum(row[key] for row in rows.values()) for key in next(iter(rows.values()))},
        }
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("roots", type=Path, nargs="+")
    print(json.dumps(summarize(parser.parse_args().roots), indent=2))
