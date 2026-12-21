import re
import sys
from collections import Counter

from inventory import IMPL_HEADER, ImplScanner, Repository
from outside_uses import ExpanderFields


class FieldReads:
    def __init__(self, repository):
        self.repository = repository
        self.fields = set(ExpanderFields(repository.text("expand/src/expand/mod.rs")).names)

    def count(self):
        reads = Counter()
        for name in self.repository.files(["expand/src/expand"]):
            for body in self.impl_bodies(self.repository.text(name)):
                for match in re.finditer(r"\bself\.([a-z_]+)(?:\.([a-z_]+))?", body):
                    field, inner = match.groups()
                    if field not in self.fields:
                        continue
                    if field == "tables" and inner and not body[match.end():].startswith("("):
                        reads[f"tables.{inner}"] += 1
                    else:
                        reads[field] += 1
        return reads

    def impl_bodies(self, text):
        scanner = ImplScanner("", text)
        lines = scanner.lines
        bodies = []
        index = 0
        while index < len(lines):
            if IMPL_HEADER.match(lines[index]):
                end = scanner.block_end(index)
                bodies.append("\n".join(lines[index : end + 1]))
                index = end
            index += 1
        return bodies


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: field_reads.py <repository> <commit>")
    reads = FieldReads(Repository(*sys.argv[1:3])).count()
    for field, count in reads.most_common():
        print(f"{count:4} {field}")
    print(f"{sum(reads.values()):4} total")


if __name__ == "__main__":
    main()
