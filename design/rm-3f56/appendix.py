import json
import re
import sys

from design_data import Section

ROW = re.compile(r"^\| `(?P<name>[a-z_0-9]+)`(?: \[(?P<trait>[A-Za-z]+)\])? \((?P<file>[^:]+):\d+, \d+\) \| (?P<rest>.*)$")
STAGE_PREFIX = "expand/src/expand/"


class Placement:
    def __init__(self, path):
        self.changes = json.load(open(path))

    def removed(self):
        return set(self.changes["removed"])

    def added(self):
        return self.changes["added"]

    def overrides(self):
        return self.changes["overrides"]


class Appendix:
    def __init__(self, report_text, inventory_path, placement):
        self.report_text = report_text
        self.section = Section(report_text, "## Appendix A", None).text
        self.inventory = {
            (function["name"], function["trait"]): function for function in json.load(open(inventory_path))
        }
        self.placement = placement

    def regenerated(self):
        lines = []
        for line in self.section.splitlines():
            match = ROW.match(line)
            if not match:
                lines.append(line)
                continue
            if match.group("name") in self.placement.removed():
                continue
            lines.append(self.row(match.group("name"), match.group("trait") or "", match.group("rest")))
        lines = self.with_added(lines)
        return self.report_text.replace(self.section, "\n".join(lines) + "\n")

    def row(self, name, trait, rest):
        function = self.inventory[(name, self.trait_key(name, trait))]
        override = self.placement.overrides().get(name)
        cells = rest.rstrip(" |").split(" | ")
        if override:
            cells = [override.get("arguments", cells[0]), override.get("owner", cells[1]),
                     override.get("build", cells[2]), override.get("callers", cells[3])]
        cells[0] = str(function["arguments"])
        file = function["file"].removeprefix(STAGE_PREFIX)
        marker = f" [{trait}]" if trait else ""
        return f"| `{name}`{marker} ({file}:{function['line']}, {function['length']}) | " + " | ".join(cells) + " |"

    def trait_key(self, name, trait):
        if (name, trait) in self.inventory:
            return trait
        for key_name, key_trait in self.inventory:
            if key_name == name and key_trait.endswith(trait):
                return key_trait
        raise KeyError(f"{name} [{trait}] is not in the inventory")

    def with_added(self, lines):
        for added in self.placement.added():
            function = self.inventory[(added["name"], "")]
            file = function["file"].removeprefix(STAGE_PREFIX)
            row = (f"| `{added['name']}` ({file}:{function['line']}, {function['length']}) | "
                   f"{function['arguments']} | {added['owner']} | {added['build']} | {added['callers']} |")
            anchor = added["after"]
            position = next(index for index, line in enumerate(lines) if line.startswith(f"| `{anchor}` "))
            lines.insert(position + 1, row)
        return lines


def main():
    if len(sys.argv) != 5:
        sys.exit("usage: appendix.py <report.md> <inventory.json> <placement.json> <output.md>")
    report_path, inventory_path, placement_path, output = sys.argv[1:5]
    text = open(report_path).read()
    revised = Appendix(text, inventory_path, Placement(placement_path)).regenerated()
    open(output, "w").write(revised)


if __name__ == "__main__":
    main()
