"""Refresh public SWARFARM game facts. No profile data or authentication."""
import argparse
import json
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASE = "https://swarfarm.com/api/v2/"


def page(directory, kind, number):
    path = directory / f"{kind}-{number}.json"
    if path.is_file():
        return json.loads(path.read_bytes())
    url = BASE + f"{kind}/?format=json&page={number}"
    # A single sequential client. Retry transport failures with backoff.
    for attempt in range(5):
        time.sleep(2.5 * 2 ** attempt)
        req = subprocess.run(
            ["curl", "--silent", "--show-error", "--compressed", "--max-time", "45",
             "--user-agent", "AutoSW-catalog/1.3 (+https://github.com/CJY-C/autosw)",
             "--write-out", "\n%{http_code}", url], capture_output=True
        )
        payload, _, status = req.stdout.rpartition(b"\n")
        if req.returncode or status in {b"502", b"503", b"504"}:
            print(f"{kind} {number}: retry {attempt + 1} ({req.returncode}, {status})",flush=True)
            continue
        if status != b"200":
            raise RuntimeError(f"SWARFARM {status!r} on {kind} page {number}. Stop and retry later.")
        data = json.loads(payload)
        if not data.get("results"):
            raise ValueError("Empty page")
        path.write_bytes(payload)
        return data
    raise RuntimeError(f"Network error on {kind} page {number}. Re-run using the same cache.")


def fetch(directory, kind):
    result = {}
    for n in range(1, 101):
        p = page(directory, kind, n)
        result.update({row["id"]: row for row in p["results"]})
        print(f"{kind} {n} · {len(result)} / {p['count']}",flush=True)
        if not p.get("next"):
            if len(result) != p["count"]:
                raise ValueError("Inconsistent pages, refresh using an empty cache")
            return result
    raise ValueError("Unexpected page count")


def skill_fact(s):
    """Extract short labels and numeric facts only. Never ship artwork or descriptions."""
    result = {
        "id": s["com2us_id"], "ref": s["id"], "name": s["name"],
        "slot": s["slot"], "hits": s["hits"], "max": s["max_level"],
        "cooltime": s["cooltime"] or 0,
        "damage": [u["amount"] if u["effect"] == "Damage +{0}%" else 0 for u in s["upgrades"]],
        "cooldowns": [i + 2 for i, u in enumerate(s["upgrades"]) if u["effect"] == "Cooltime Turn -{0}"],
        "effects": list(dict.fromkeys(y["effect"]["name"] for y in s["effects"])),
    }
    for flag in ["passive", "random", "aoe"]:
        if s[flag]:
            result[flag] = True
    if s["multiplier_formula"]:
        result["formula"] = s["multiplier_formula"]
        try:
            raw = json.loads(s["multiplier_formula_raw"])
        except (TypeError, ValueError):
            raw = []
        if isinstance(raw, list) and all(isinstance(v, list) for v in raw):
            result["terms"] = raw
    return result


def publish(monsters, skills):
    # Keep the reference lookup distinct from exported account data.
    units, moves = {}, {}
    for m in monsters.values():
        if not m["com2us_id"]:
            continue
        ids = [n for n in m["skills"] if n in skills]
        if not ids:
            continue
        record = {"name": m["name"], "ref": m["id"], "skills": ids}
        if m["leader_skill"]:
            record["leader"] = {k: m["leader_skill"][k] for k in ("attribute", "amount", "area", "element")}
        units[m["com2us_id"]] = record
        for n in ids:
            moves[n] = skill_fact(skills[n])
    if 1090 not in units[16613]["skills"] or moves[1090]["id"] != 7808:
        raise ValueError("Check current SWARFARM schema and identifiers")
    def lines(data):
        return ",\n".join(f'"{i}":' + json.dumps(data[i], ensure_ascii=False, separators=(",", ":")) for i in sorted(data))
    payload = '{"units":{\n' + lines(units) + '\n},"skills":{\n' + lines(moves) + '\n}}\n'
    (ROOT / "data").mkdir(exist_ok=True)
    (ROOT / "data/catalog.json").write_text(payload, encoding="utf-8", newline="\n")
    print(f"Included {len(units)} monster forms and {len(moves)} skills.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path, help="empty cache directory outside the repository")
    args = parser.parse_args()
    args.cache.mkdir(exist_ok=True, parents=True)
    monsters = fetch(args.cache, "monsters")
    skills = fetch(args.cache, "skills")
    publish(monsters, skills)


if __name__ == "__main__":
    main()
