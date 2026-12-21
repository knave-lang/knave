import re
import sys
from collections import defaultdict

from design_data import NAME, STAGE, DesignReport
from inventory import Repository

FILE_LIMIT = 150
RETIRED_IMPORTS = {"Expander", "ExpansionTables", "PendingItem"}
ROOT_FOLDERS = ("prelude/", "session/", "assembly/")
ROOT_FILES = {"mod.rs", "session.rs"}
TRAIT_FILES = {
    "request": "requests/request.rs",
    "handlers": "requests/handled.rs",
    "registry": "requests/handled.rs",
    "operation": "requests/handled.rs",
}


class ObjectDependencies:
    def __init__(self, report):
        self.report = report

    def named(self, design_object):
        names = set()
        for written in design_object.asks + design_object.uses:
            names.update(self.types_in(written))
        request = self.report.requests.get(design_object.name)
        if request:
            names.update(self.types_in(request.answer))
        return {name for name in names if name in self.report.objects and name != design_object.name}

    def types_in(self, written):
        return re.findall(r"[A-Z][A-Za-z]+", written)


class TodayImports:
    def __init__(self, report, repository):
        self.report = report
        self.repository = repository
        self.today_paths = {
            path.rsplit("/", 1)[-1]: path for path in repository.files(["expand/src/expand"])
        }

    def edges(self):
        self.retired = []
        found = []
        stems_to_new = self.existing_stems()
        for new_path, tree_file in self.report.tree.items():
            for stem in re.findall(r"existing `([a-z_0-9]+\.rs)`", tree_file.holds):
                today = self.today_paths.get(stem)
                if not today:
                    continue
                for imported_stem, item in self.imports(today):
                    if item in RETIRED_IMPORTS and not self.is_root(new_path):
                        self.retired.append((new_path, item))
                        continue
                    target = self.target(imported_stem, item, stems_to_new)
                    if target and target != new_path:
                        found.append((new_path, target, f"today's import of {item} in {stem}"))
        return found

    def is_root(self, path):
        return path in ROOT_FILES or path.startswith(ROOT_FOLDERS)

    def existing_stems(self):
        mapping = {}
        for new_path, tree_file in self.report.tree.items():
            for stem in re.findall(r"existing `([a-z_0-9]+)\.rs`", tree_file.holds):
                mapping[stem] = new_path
        return mapping

    def target(self, imported_stem, item, stems_to_new):
        design_object = self.report.objects.get(item)
        if design_object and design_object.kind != "existing":
            return design_object.file
        return stems_to_new.get(imported_stem)

    def imports(self, today_path):
        text = self.without_expander_impls(self.repository.text(today_path))
        body = "\n".join(line for line in text.splitlines() if not line.startswith("use "))
        found = []
        for statement in re.findall(r"^use (super|crate::expand)(::[^;]+);", text, re.M | re.S):
            for stem, item in self.items(statement[1]):
                if re.search(r"\b" + re.escape(item) + r"\b", body):
                    found.append((stem, item))
        return found

    def items(self, path):
        flat = re.sub(r"\s+", "", path)
        found = []
        self.expand(flat.lstrip(":"), "", found)
        return found

    def expand(self, path, stem, found):
        if path.startswith("{") and path.endswith("}"):
            for part in self.split(path[1:-1]):
                self.expand(part, stem, found)
            return
        head, separator, rest = path.partition("::")
        if not separator:
            name = head.split(" as ")[0]
            found.append((stem or name, name))
            return
        self.expand(rest, head if head not in ("super", "self") else stem, found)

    def split(self, inner):
        parts, depth, current = [], 0, ""
        for character in inner:
            depth += character == "{"
            depth -= character == "}"
            if character == "," and depth == 0:
                parts.append(current)
                current = ""
            else:
                current += character
        return [part for part in parts + [current] if part]

    def without_expander_impls(self, text):
        lines = text.splitlines()
        kept, skip_until = [], -1
        for index, line in enumerate(lines):
            if index <= skip_until:
                continue
            if re.match(r"^impl(<[^>]*>)?\s+([A-Za-z_:]+\s+for\s+)?Expander\b", line):
                depth = 0
                for end in range(index, len(lines)):
                    depth += lines[end].count("{") - lines[end].count("}")
                    if depth == 0 and "{" in "".join(lines[index : end + 1]):
                        skip_until = end
                        break
                continue
            if line.strip() == "#[cfg(test)]":
                break
            kept.append(line)
        return "\n".join(kept)


class FileGraph:
    def __init__(self, report, repository):
        self.report = report
        self.edges = defaultdict(dict)
        dependencies = ObjectDependencies(report)
        for design_object in report.objects.values():
            for name in dependencies.named(design_object):
                self.add(design_object.file, report.objects[name].file, f"{design_object.name} names {name}")
            trait_file = TRAIT_FILES.get(design_object.kind)
            if trait_file:
                self.add(design_object.file, trait_file, f"{design_object.name} implements the trait")
        self.retired_imports = []
        if repository:
            imports = TodayImports(report, repository)
            for source, target, why in imports.edges():
                self.add(source, target, why)
            self.retired_imports = imports.retired

    def add(self, source, target, why):
        if source != target:
            self.edges[source].setdefault(target, why)

    def cycles(self):
        return [component for component in self.components(self.edges) if len(component) > 1]

    def sibling_cycles(self):
        found = []
        for folder in sorted(self.folders()):
            graph = defaultdict(dict)
            for source, targets in self.edges.items():
                for target, why in targets.items():
                    child_source, child_target = self.child(folder, source), self.child(folder, target)
                    if child_source and child_target and child_source != child_target:
                        graph[child_source].setdefault(child_target, f"{source} -> {target}: {why}")
            for component in self.components(graph):
                if len(component) > 1:
                    found.append((folder, component, graph))
        return found

    def folders(self):
        found = {""}
        for path in self.report.tree:
            parts = path.split("/")[:-1]
            for depth in range(1, len(parts) + 1):
                found.add("/".join(parts[:depth]) + "/")
        return found

    def child(self, folder, path):
        if not path.startswith(folder):
            return None
        rest = path[len(folder) :]
        head = rest.split("/")[0]
        if "/" in rest:
            return head
        return head.removesuffix(".rs")

    def components(self, graph):
        index_of, low, stack, on_stack, found = {}, {}, [], set(), []
        counter = [0]
        nodes = set(graph) | {target for targets in graph.values() for target in targets}

        def visit(node):
            index_of[node] = low[node] = counter[0]
            counter[0] += 1
            stack.append(node)
            on_stack.add(node)
            for target in graph.get(node, {}):
                if target not in index_of:
                    visit(target)
                    low[node] = min(low[node], low[target])
                elif target in on_stack:
                    low[node] = min(low[node], index_of[target])
            if low[node] == index_of[node]:
                component = []
                while True:
                    member = stack.pop()
                    on_stack.discard(member)
                    component.append(member)
                    if member == node:
                        break
                found.append(component)

        sys.setrecursionlimit(10000)
        for node in sorted(nodes):
            if node not in index_of:
                visit(node)
        return found


CUMULATIVE_KINDS = {"handlers", "registry"}
CONCRETE_KINDS = {"root", "root view", "session view", "handlers", "registry", "operation", "host"}
TODAY_KINDS = {"existing"}


class Exemptions:
    def __init__(self, report, built_at):
        self.report = report
        self.built_at = built_at
        self.takes_functions = {function.owner.strip("`") for function in report.functions}

    def reason(self, design_object, needed):
        needed_object = self.report.objects[needed]
        needed_build = self.report.builds[self.built_at[needed]].name
        if design_object.kind == "group":
            return "a group's field holds today's type until its owner moves"
        if needed_object.kind == "problems":
            return "moved code calls today's ExpandProblems until u01 to u03"
        if design_object.kind in CUMULATIVE_KINDS:
            return "a handlers or registry object gains each impl with its request or form"
        if needed_object.kind in TODAY_KINDS:
            return "the type exists today"
        if needed_build.startswith("u"):
            return "a u-build carves the object out of a type that holds its code today"
        if design_object.kind in CONCRETE_KINDS and needed in self.takes_functions:
            return "a concrete object calls the unmoved method through Expander::over"
        return None


class BuildOrder:
    def __init__(self, report):
        self.report = report
        self.position = {build.name: index for index, build in enumerate(report.builds)}
        self.built_at = {}
        for build in report.builds:
            for name in build.objects:
                self.built_at.setdefault(name, self.position[build.name])

    def missing_prerequisites(self):
        return [entry for entry in self.checked() if not entry[2]]

    def exempted(self):
        return [entry for entry in self.checked() if entry[2]]

    def checked(self):
        dependencies = ObjectDependencies(self.report)
        exemptions = Exemptions(self.report, self.built_at)
        found = []
        for name, design_object in self.report.objects.items():
            at = self.built_at.get(name)
            if at is None:
                found.append((name, "is in no build", None))
                continue
            for needed in sorted(dependencies.named(design_object)):
                problem = self.problem(needed, at)
                if problem:
                    exemption = None
                    if problem.startswith("built later"):
                        exemption = exemptions.reason(design_object, needed)
                    found.append((name, f"{self.report.builds[at].name} needs {needed}: {problem}", exemption))
        return found

    def problem(self, needed, at):
        needed_at = self.built_at.get(needed)
        if needed_at is None:
            return "built nowhere"
        if needed_at > at:
            return f"built later, in {self.report.builds[needed_at].name}"
        request = self.report.requests.get(needed)
        if not request or request.final_build == "-" or self.position.get(request.final_build, 0) <= at:
            return None
        temporary = self.report.temporary_handlers.get(needed)
        if temporary and self.position.get(temporary[0], len(self.position)) <= at:
            return None
        return f"its handler comes in {request.final_build} and no temporary handler covers it"


class FunctionOrder:
    def __init__(self, report, order):
        self.report = report
        self.order = order

    def early_calls(self):
        found = []
        for function in self.report.functions:
            callee_build = self.order.position.get(function.build)
            for caller in self.callers(function.callers):
                design_object = self.report.objects.get(caller)
                caller_build = self.order.built_at.get(caller)
                if not design_object or caller_build is None or callee_build is None or caller_build >= callee_build:
                    continue
                found.append((design_object, caller_build, function, self.cover(design_object, caller_build, function)))
        return found

    def uncovered(self):
        return [call for call in self.early_calls() if not call[3]]

    def cover(self, design_object, caller_build, function):
        if design_object.kind in CONCRETE_KINDS:
            return "a concrete caller calls the unmoved method through Expander::over"
        owner = function.owner.strip("`")
        for request in design_object.asks:
            temporary = self.report.temporary_handlers.get(request)
            if temporary and temporary[2] == owner and self.order.position[temporary[0]] <= caller_build:
                return f"through {request}'s temporary handler"
        return None

    def callers(self, written):
        body = written.split(":", 1)[1] if ":" in written else ""
        names = []
        for part in body.split(","):
            match = re.match(r"\s*([A-Za-z_/.]+)(?: \d+)?\s*$", part)
            if match:
                names.append(match.group(1))
        return names


class TreeShape:
    def __init__(self, report):
        self.report = report

    def oversized(self):
        return [(path, tree_file.lines) for path, tree_file in self.report.tree.items() if tree_file.lines > FILE_LIMIT]

    def lone_folders(self):
        counts = defaultdict(int)
        for path in self.report.tree:
            folder = path.rsplit("/", 1)[0] + "/" if "/" in path else ""
            counts[folder] += 1
        return [folder for folder, count in counts.items() if folder and count < 2]

    def largest(self):
        return max(self.report.tree.values(), key=lambda tree_file: tree_file.lines)


def main():
    if len(sys.argv) not in (2, 4):
        sys.exit("usage: check_design.py <report.md> [<repository> <commit>]")
    report = DesignReport(sys.argv[1])
    repository = Repository(sys.argv[2], sys.argv[3]) if len(sys.argv) == 4 else None
    graph = FileGraph(report, repository)
    order = BuildOrder(report)
    shape = TreeShape(report)
    cycles = graph.cycles()
    sibling = graph.sibling_cycles()
    missing = order.missing_prerequisites()
    print(f"objects {len(report.objects)}, files {len(report.tree)}, folders {len(graph.folders())}, builds {len(report.builds)}")
    print(f"file edges {sum(len(targets) for targets in graph.edges.values())}")
    if graph.retired_imports:
        print(f"imports of {sorted(RETIRED_IMPORTS)} dropped, because s02, s04 and m26 remove them: "
              f"{', '.join(sorted(path for path, _ in graph.retired_imports))}")
    print(f"file cycles: {len(cycles)}")
    for component in cycles:
        print("  ", " -> ".join(sorted(component)))
    print(f"sibling-folder cycles: {len(sibling)}")
    for folder, component, folder_graph in sibling:
        print(f"   in {folder or STAGE}: {sorted(component)}")
        for source in component:
            for target, why in folder_graph[source].items():
                if target in component:
                    print(f"      {source} -> {target} ({why})")
    exempted = order.exempted()
    print(f"prerequisites built later under a rule of section 11.2: {len(exempted)}")
    for rule in sorted({entry[2] for entry in exempted}):
        print(f"   {sum(1 for entry in exempted if entry[2] == rule)}: {rule}")
    print(f"missing prerequisites: {len(missing)}")
    for name, problem, _ in missing:
        print(f"   {name}: {problem}")
    calls = FunctionOrder(report, order)
    early = calls.early_calls()
    uncovered = calls.uncovered()
    print(f"calls from an object moved before the function it calls: {len(early)}, uncovered: {len(uncovered)}")
    for design_object, caller_build, function, _ in uncovered:
        print(f"   {report.builds[caller_build].name} {design_object.name} calls {function.name}, moved in {function.build}")
    print(f"files over {FILE_LIMIT} lines: {shape.oversized()}; largest {shape.largest().path} {shape.largest().lines}")
    print(f"folders with fewer than two files: {shape.lone_folders()}")


if __name__ == "__main__":
    main()
