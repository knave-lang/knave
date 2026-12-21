import re
from dataclasses import dataclass, field

STAGE = "expand/src/expand/"
NAME = re.compile(r"`([^`]+)`")


@dataclass
class DesignObject:
    build: str
    name: str
    kind: str
    file: str
    fields: int
    methods: int
    trait_methods: int
    non_private: int
    lines: int
    asks: list = field(default_factory=list)
    uses: list = field(default_factory=list)


@dataclass
class TreeFile:
    path: str
    holds: str
    exposed: str
    lines: int


@dataclass
class DesignRequest:
    name: str
    sort: str
    answer: str
    handler: str
    handler_file: str
    value_file: str
    final_build: str
    temporary: str


@dataclass
class Build:
    name: str
    slice: int
    objects: list
    final_handlers: list
    moved: int
    inherent_after: int
    non_private_after: int
    temporary_after: int


@dataclass
class PlacedFunction:
    name: str
    file: str
    line: int
    trait: str
    owner: str
    build: str
    call_sites: int
    callers: str


class Section:
    def __init__(self, text, start, end):
        begin = text.index(start)
        self.text = text[begin : text.index(end, begin + len(start))] if end else text[begin:]

    def table_rows(self):
        rows = []
        for line in self.text.splitlines():
            if line.startswith("| ") and not line.startswith("| ---"):
                rows.append([cell.strip() for cell in line.strip().strip("|").split(" | ")])
        return rows


class DesignReport:
    def __init__(self, path):
        self.text = open(path).read()
        self.objects = self.read_objects()
        self.tree = self.read_tree()
        self.requests = self.read_requests()
        self.builds = self.read_builds()
        self.temporary_handlers = self.read_temporary_handlers()
        self.functions = self.read_functions()

    def object_named(self, name):
        return self.objects.get(name)

    def read_objects(self):
        rows = Section(self.text, "### 9.1 Every object", "### 9.2").table_rows()
        objects = {}
        for row in rows[1:]:
            build, name, kind, path = row[0], NAME.search(row[1]).group(1), row[2], NAME.search(row[3]).group(1)
            numbers = [int(cell) for cell in row[4:9]]
            objects[name] = DesignObject(build, name, kind, path, *numbers)
        self.read_dependencies(objects)
        return objects

    def read_dependencies(self, objects):
        entries = Section(self.text, "### 9.2", "## 10.").text
        for entry in re.split(r"\n(?=\*\*[a-z]\d\d `)", entries):
            header = re.match(r"\*\*[a-z]\d\d `([^`]+)`\*\*", entry)
            if not header or header.group(1) not in objects:
                continue
            line = re.search(r"^- (?:Bounds|Asks): (.*)$", entry, re.M)
            if not line:
                continue
            asks, _, rest = line.group(1).partition(" Uses: ")
            uses = rest.split(" Used by: ")[0]
            objects[header.group(1)].asks = NAME.findall(asks)
            objects[header.group(1)].uses = NAME.findall(uses)

    def read_tree(self):
        section = Section(self.text, "## 8. The module tree", "## 9.").text
        files = {}
        folder = None
        for line in section.splitlines():
            heading = re.match(r"^\*\*`([^`]+)`\*\*", line)
            if heading:
                folder = heading.group(1)
                folder = "" if folder == STAGE else folder
                continue
            if folder is not None and line.startswith("| `"):
                cells = [cell.strip() for cell in line.strip().strip("|").split(" | ")]
                path = folder + NAME.search(cells[0]).group(1)
                files[path] = TreeFile(path, cells[1], cells[2], int(cells[3]))
        return files

    def read_requests(self):
        rows = Section(self.text, "## 10. The requests", "## 11.").table_rows()
        requests = {}
        for row in rows[1:]:
            name = NAME.search(row[0]).group(1)
            handler = NAME.findall(row[3])
            requests[name] = DesignRequest(
                name, row[1], row[2], handler[0], handler[1] if len(handler) > 1 else "",
                NAME.search(row[4]).group(1), row[6], row[7],
            )
        return requests

    def read_builds(self):
        rows = Section(self.text, "### 11.5", "### 11.6").table_rows()
        builds = []
        for row in rows[1:]:
            builds.append(
                Build(
                    row[0], int(row[1]), NAME.findall(row[2]),
                    [] if row[3] == "-" else NAME.findall(row[3]),
                    int(row[4]), int(row[5]), int(row[6]), int(row[7]),
                )
            )
        return builds

    def read_temporary_handlers(self):
        section = Section(self.text, "Temporary handlers, in the order they appear", "### 11.3")
        handlers = {}
        for row in section.table_rows()[1:]:
            reaches = NAME.search(row[4]).group(1) if len(row) > 4 else ""
            handlers[NAME.search(row[0]).group(1)] = (row[1], row[3], reaches)
        return handlers

    def read_functions(self):
        rows = Section(self.text, "## Appendix A", None).table_rows()
        functions = []
        for row in rows[1:]:
            header = re.match(r"`([a-z_0-9]+)`(?: \[([A-Za-z]+)\])? \(([^:]+):(\d+), \d+\)", row[0])
            if not header:
                continue
            sites = re.match(r"(\d+)", row[4])
            functions.append(
                PlacedFunction(
                    header.group(1), header.group(3), int(header.group(4)), header.group(2) or "",
                    row[2], row[3], int(sites.group(1)) if sites else 0, row[4],
                )
            )
        return functions
