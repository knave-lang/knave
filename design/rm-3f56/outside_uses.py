import json
import re
import sys

from inventory import IMPL_HEADER, Repository


class ExpanderFields:
    def __init__(self, text):
        body = text[text.index("pub struct Expander<") :]
        body = body[: body.index("\n}\n")]
        self.names = re.findall(r"^\s+(?:pub(?:\([^)]*\))?\s+)?([a-z_]+):", body, re.M)


class OutsideScanner:
    def __init__(self, name, text, fields, methods):
        self.name = name
        self.lines = text.splitlines()
        self.fields = fields
        self.methods = methods

    def uses(self):
        found = []
        inside_impl_until = -1
        test_from = self.test_module_start()
        for index, line in enumerate(self.lines):
            if index <= inside_impl_until:
                continue
            if IMPL_HEADER.match(line):
                inside_impl_until = self.block_end(index)
                continue
            found.extend(self.line_uses(index, line, "test" if index >= test_from else "production"))
        return found

    def line_uses(self, index, line, where):
        found = []
        if re.search(r"\bExpander\b", line) and not line.lstrip().startswith("//"):
            found.append(self.use(index, where, "names Expander", line))
        for match in re.finditer(r"\b(?:expander|self\.expander|session\.expander)\.([a-z_]+)\b(\s*\()?", line):
            member, called = match.group(1), match.group(2)
            if called and member in self.methods:
                found.append(self.use(index, where, f"calls {member}", line))
            elif not called and member in self.fields:
                found.append(self.use(index, where, f"reads field {member}", line))
        return found

    def use(self, index, where, kind, line):
        return {"file": self.name, "line": index + 1, "where": where, "use": kind, "text": line.strip()}

    def test_module_start(self):
        for index, line in enumerate(self.lines):
            if line.strip() == "#[cfg(test)]" and index + 1 < len(self.lines) and "mod tests" in self.lines[index + 1]:
                return index
        return len(self.lines)

    def block_end(self, start):
        depth = 0
        for index in range(start, len(self.lines)):
            depth += self.lines[index].count("{") - self.lines[index].count("}")
            if depth == 0 and "{" in "".join(self.lines[start : index + 1]):
                return index
        return len(self.lines) - 1


def main():
    if len(sys.argv) != 5:
        sys.exit("usage: outside_uses.py <repository> <commit> <inventory.json> <output.json>")
    repository_path, commit, inventory_path, output = sys.argv[1:5]
    repository = Repository(repository_path, commit)
    fields = ExpanderFields(repository.text("expand/src/expand/mod.rs")).names
    methods = {function["name"] for function in json.load(open(inventory_path))}
    found = []
    for name in repository.files(["expand/src", "src", "tests", "build.rs"]):
        found.extend(OutsideScanner(name, repository.text(name), set(fields), methods).uses())
    json.dump(found, open(output, "w"), indent=1)
    for use in found:
        print(f"{use['file']}:{use['line']} [{use['where']}] {use['use']}: {use['text'][:90]}")


if __name__ == "__main__":
    main()
