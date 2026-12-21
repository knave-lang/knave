import json
import re
import subprocess
import sys
from dataclasses import dataclass, asdict, field


IMPL_HEADER = re.compile(r"^impl(?:<[^>]*>)?\s+(?:(?P<trait>[A-Za-z_:]+)\s+for\s+)?Expander\b")
FUNCTION = re.compile(r"^\s*(?P<vis>pub(?:\([^)]*\))?\s+)?fn\s+(?P<name>[a-z_][a-z0-9_]*)")
SEARCH_ROOTS = ["expand/src", "src", "tests", "build.rs", "xtask/src"]


@dataclass
class Function:
    name: str
    file: str
    line: int
    length: int
    arguments: int
    visibility: str
    trait: str
    test_only: bool
    call_sites: dict = field(default_factory=dict)


class Repository:
    def __init__(self, path, commit):
        self.path = path
        self.commit = commit

    def files(self, roots):
        output = self.git("ls-tree", "-r", "--name-only", self.commit, "--", *roots)
        return [name for name in output.splitlines() if name.endswith(".rs")]

    def text(self, name):
        return self.git("show", f"{self.commit}:{name}")

    def git(self, *arguments):
        return subprocess.run(
            ["git", "-C", self.path, *arguments], check=True, capture_output=True, text=True
        ).stdout


class ImplScanner:
    def __init__(self, name, text):
        self.name = name
        self.lines = text.splitlines()

    def functions(self):
        found = []
        index = 0
        while index < len(self.lines):
            header = IMPL_HEADER.match(self.lines[index])
            if header:
                end = self.block_end(index)
                found.extend(self.block_functions(index, end, header.group("trait") or ""))
                index = end
            index += 1
        return found

    def block_end(self, start):
        depth = 0
        for index in range(start, len(self.lines)):
            depth += self.lines[index].count("{") - self.lines[index].count("}")
            if depth == 0 and "{" in "".join(self.lines[start : index + 1]):
                return index
        return len(self.lines) - 1

    def block_functions(self, start, end, trait):
        found = []
        index = start + 1
        while index < end:
            match = FUNCTION.match(self.lines[index])
            if match and self.lines[index].startswith("    ") and not self.lines[index].startswith("     "):
                function_end = self.function_end(index)
                found.append(
                    Function(
                        name=match.group("name"),
                        file=self.name,
                        line=index + 1,
                        length=function_end - index + 1,
                        arguments=self.argument_count(index),
                        visibility=(match.group("vis") or "").strip(),
                        trait=trait,
                        test_only=self.lines[index - 1].strip() == "#[cfg(test)]",
                    )
                )
                index = function_end
            index += 1
        return found

    def function_end(self, start):
        depth = 0
        opened = False
        for index in range(start, len(self.lines)):
            depth += self.lines[index].count("{") - self.lines[index].count("}")
            opened = opened or "{" in self.lines[index]
            if opened and depth == 0:
                return index
            if not opened and self.lines[index].rstrip().endswith(";"):
                return index
        return start

    def argument_count(self, start):
        signature = ""
        for index in range(start, len(self.lines)):
            signature += self.lines[index]
            if "{" in self.lines[index] or self.lines[index].rstrip().endswith(";"):
                break
        inside = signature[signature.index("(") + 1 :]
        depth, parts, current = 1, [], ""
        for character in inside:
            if character in "(<[":
                depth += 1
            elif character in ")>]":
                depth -= 1
                if depth == 0:
                    break
            if character == "," and depth == 1:
                parts.append(current)
                current = ""
            else:
                current += character
        parts.append(current)
        parts = [part.strip() for part in parts if part.strip()]
        return len([part for part in parts if not re.match(r"^(&('\w+\s+)?)?(mut\s+)?self\b", part)])


class CallSiteCounter:
    def __init__(self, repository, files):
        self.texts = {name: repository.text(name) for name in files}

    def count(self, function):
        pattern = re.compile(r"(?:\.|::)" + re.escape(function.name) + r"\s*(?:::<[^>]*>)?\(")
        sites = {}
        for name, text in self.texts.items():
            hits = len(pattern.findall(text))
            if hits:
                sites[name] = hits
        return sites


class Inventory:
    def __init__(self, repository):
        self.repository = repository

    def build(self):
        stage_files = [name for name in self.repository.files(["expand/src/expand"])]
        functions = []
        for name in stage_files:
            functions.extend(ImplScanner(name, self.repository.text(name)).functions())
        counter = CallSiteCounter(self.repository, self.repository.files(SEARCH_ROOTS))
        for function in functions:
            function.call_sites = counter.count(function)
        return functions


def main():
    if len(sys.argv) != 4:
        sys.exit("usage: inventory.py <repository> <commit> <output.json>")
    repository_path, commit, output = sys.argv[1:4]
    functions = Inventory(Repository(repository_path, commit)).build()
    with open(output, "w") as handle:
        json.dump([asdict(function) for function in functions], handle, indent=1)
    inherent = [function for function in functions if not function.trait]
    print(
        f"{commit}: {len(inherent)} inherent, "
        f"{sum(1 for function in inherent if function.visibility)} non-private, "
        f"{len(functions) - len(inherent)} trait, "
        f"{len({function.file for function in functions})} files"
    )


if __name__ == "__main__":
    main()
