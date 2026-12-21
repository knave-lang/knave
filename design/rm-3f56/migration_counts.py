import json
import re
import sys

from design_data import DesignReport, Section

OVER_FROM = "s04"
OVER_UNTIL = "z03"
STAYS_ON_EXPANDER = "Expander"


class ExpanderCounts:
    def __init__(self, report, inventory_path):
        self.report = report
        self.visibility = {
            (function["name"], function["trait"]): bool(function["visibility"])
            for function in json.load(open(inventory_path))
        }

    def rows(self):
        functions = [function for function in self.report.functions if not function.trait]
        inherent = len(functions)
        non_private = sum(1 for function in functions if self.visibility[(function.name, "")])
        live = set()
        rows = []
        for build in self.report.builds:
            moved = [function for function in functions
                     if function.build == build.name and function.owner.strip("`") != STAYS_ON_EXPANDER]
            inherent -= len(moved)
            non_private -= sum(1 for function in moved if self.visibility[(function.name, "")])
            if build.name == OVER_FROM:
                inherent += 1
            if build.name == OVER_UNTIL:
                inherent -= 1
            live = self.live_temporary_handlers(build.name, live)
            rows.append((build.name, len(moved), inherent, non_private, len(live)))
        return rows

    def live_temporary_handlers(self, build, live):
        for request, (first, final, _) in self.report.temporary_handlers.items():
            if first == build:
                live = live | {request}
            if final == build:
                live = live - {request}
        return live


class BuildTable:
    def __init__(self, text):
        self.text = text
        self.section = Section(text, "### 11.5", "### 11.6").text

    def rewritten(self, rows):
        counts = {row[0]: row[1:] for row in rows}
        lines = []
        for line in self.section.splitlines():
            match = re.match(r"^\| ([a-z]\d\d) \|", line)
            if match and match.group(1) in counts:
                cells = line.strip().strip("|").split(" | ")
                moved, inherent, non_private, live = counts[match.group(1)]
                cells[4:8] = [str(moved), str(inherent), str(non_private), str(live)]
                line = "| " + " | ".join(cell.strip() for cell in cells) + " |"
            lines.append(line)
        return self.text.replace(self.section, "\n".join(lines) + ("\n" if self.section.endswith("\n") else ""))


def main():
    if len(sys.argv) not in (3, 4):
        sys.exit("usage: migration_counts.py <report.md> <inventory.json> [<rewritten.md>]")
    report = DesignReport(sys.argv[1])
    rows = ExpanderCounts(report, sys.argv[2]).rows()
    differences = 0
    for build, row in zip(report.builds, rows):
        table = (build.moved, build.inherent_after, build.non_private_after, build.temporary_after)
        if table != row[1:]:
            differences += 1
            print(f"{build.name}: table {table}, computed {row[1:]}")
    print(f"builds whose counts differ from the computed ones: {differences}")
    rises = [row[0] for previous, row in zip(rows, rows[1:]) if row[2] > previous[2] or row[3] > previous[3]]
    print(f"builds where Expander's inherent or non-private count rises: {rises}")
    print(f"most temporary handlers live at once: {max(row[4] for row in rows)}")
    if len(sys.argv) == 4:
        open(sys.argv[3], "w").write(BuildTable(report.text).rewritten(rows))


if __name__ == "__main__":
    main()
