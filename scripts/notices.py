"""Ship upstream browser runtime notices alongside the static export."""

from pathlib import Path

web = Path(__file__).resolve().parents[1] / "apps/web"
items = [
    (web.parents[1] / "NOTICE").read_text(),
    (web.parents[1] / "THIRD_PARTY_NOTICES.md").read_text(),
]
for name in [
    "next",
    "react",
    "react-dom",
    "lucide-react",
    "tailwindcss",
    "@radix-ui/react-slot",
    "class-variance-authority",
    "clsx",
    "tailwind-merge",
]:
    root = web / "node_modules" / name
    notice = next(p for p in root.iterdir() if p.name.lower().startswith("license"))
    items.append(name + "\n" + notice.read_text())
(web / "public/notices.txt").write_text("\n\n".join(items))
