"""仅供测试在临时工作区中显式调用。"""
import sys
from pathlib import Path
Path("called.txt").write_text(sys.argv[1], encoding="utf-8")
print(sys.argv[1], file=sys.stderr if int(sys.argv[2]) else sys.stdout)
sys.exit(int(sys.argv[2]))
