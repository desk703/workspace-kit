#!/usr/bin/env python3
"""Run the same public CLI checks against one or two trusted wk binaries."""
import argparse
import collections
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import unittest

import suite


def digest(paths):
    h = hashlib.sha256()
    for path in paths:
        h.update(path.relative_to(Path(__file__).resolve().parent).as_posix().encode() + b"\0" + hashlib.sha256(path.read_bytes()).digest())
    return h.hexdigest()


def suite_id():
    here = Path(__file__).resolve()
    files = [here, here.with_name("suite.py")]
    for path in sorted(suite.SAMPLES.rglob("*")):
        if path.is_file() and "__pycache__" not in path.parts:
            files.append(path)
    return digest(files)


def run(binary, label):
    path = shutil.which(binary)
    if not path:
        raise SystemExit(f"找不到可执行文件 {binary}")
    path = Path(path).resolve()
    version = subprocess.check_output([path, "version"], text=True, timeout=15).strip()
    fingerprint = hashlib.sha256(path.read_bytes()).hexdigest()
    print(f"\n{label}  {version}  sha256={fingerprint[:12]}")
    results = {}
    calls = 0
    tests = unittest.defaultTestLoader.loadTestsFromModule(suite)
    for group in tests:
        for case in group:
            case.binary = str(path)
            name = case.id().removeprefix("suite.").replace(".test_", ".")
            result = unittest.TestResult()
            case.run(result)
            issues = result.failures + result.errors + result.skipped
            state = "FAIL" if issues else "PASS"
            trace = getattr(case, "trace", [])
            calls += sum(cmd[1] == "wk" for cmd in trace)
            row = dict(state=state, notes=getattr(case, "notes", {}))
            if not result.testsRun or result.unexpectedSuccesses or result.expectedFailures:
                raise RuntimeError(f"无可用判定结果 {name}")
            if issues:
                row.update(detail=issues[0][1], commands=trace)
                print("FAIL", name, row["detail"].strip().splitlines()[-1][:195])
            if row["notes"]:
                print("观察", name, row["notes"])
            if name in results:
                raise RuntimeError(f"重复的用例标识 {name}")
            results[name] = row
    if not results:
        raise SystemExit("未发现测试用例")
    counts = collections.Counter(r["state"] for r in results.values())
    print(f"{len(results)} 项场景，{calls} 次 wk 调用，通过 {counts['PASS']}，失败 {counts['FAIL']}")
    return dict(version=version, sha256=fingerprint, calls=calls, cases=results)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("candidate", help="待测 wk 路径")
    parser.add_argument("--compare", help="可选的对照版 wk 路径")
    parser.add_argument("--report", type=Path, help="输出 JSON 报告")
    args = parser.parse_args()
    data = {"suite": suite_id()}
    print("用例指纹", data["suite"][:12])
    if args.compare:
        data["baseline"] = run(args.compare, "对照版")
    data["candidate"] = run(args.candidate, "待测版")
    rows = data["candidate"]["cases"]
    if args.compare:
        data["changes"] = {}
        for name, row in rows.items():
            prev = data["baseline"]["cases"][name]
            if (prev["state"], prev["notes"]) != (row["state"], row["notes"]):
                change = f"{prev['state']} {prev['notes']} -> {row['state']} {row['notes']}"
                print("差异", name, change)
                data["changes"][name] = change
        if not data["changes"]:
            print("两版场景结果与观察项一致")
    if data["suite"] != suite_id():
        raise SystemExit("测试期间用例或样本发生变化，请核对")
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return int(any(r["state"] != "PASS" for r in rows.values()))


if __name__ == "__main__":
    sys.exit(main())
