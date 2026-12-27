import re
import sys
from pathlib import Path

LINE_LIMIT = 400
WORD_LIMIT = 3500
FENCE = "```"
CUT = "cut"
ROW_NOTE = "\0"


class Placement:
    COLUMN_BREAK = re.compile(r"(?<=.) \| ")

    def __init__(self, table):
        _header, *rows = table.splitlines()
        self.moves = [Move(*self.COLUMN_BREAK.split(row)) for row in rows]

    def files(self):
        return list(dict.fromkeys(move.file for move in self.moves if move.is_kept()))


class Move:
    def __init__(self, marker, file, heading=""):
        self.marker = marker.replace("\\n", "\n")
        self.file = file
        self.heading = heading

    def is_kept(self):
        return self.file != CUT


class Unit:
    def __init__(self, text):
        self.text = text

    def starts_with(self, marker):
        return self.text.startswith(marker)

    def is_heading(self):
        return self.text.startswith("#")


class Sentences:
    END = re.compile(r"\.\*{0,2} (?=[A-Z`(\[*])")

    def __init__(self, text):
        self.text = text

    def split(self):
        pieces, start = [], 0
        for end in self.END.finditer(self.text):
            if self.is_outside_code(end.start()):
                pieces.append(self.text[start : end.end() - 1])
                start = end.end()
        return pieces + [self.text[start:]]

    def is_outside_code(self, position):
        without_literal_backticks = self.text[:position].replace("``` ", "").replace(" ```", "")
        return without_literal_backticks.count("`") % 2 == 0


class Line:
    BULLET = re.compile(r"(\s*)([-*] |\d+\. )?")
    LEAD = re.compile(r"- \*\*([^*]+)\.\*\* ")

    def __init__(self, text):
        self.text = text

    def units(self):
        lead = self.LEAD.match(self.text)
        if lead:
            return [f"## {lead.group(1)}", *Line(self.text[lead.end() :]).units()]
        if len(self.text) <= LINE_LIMIT:
            return [self.text]
        if self.text.startswith("|"):
            return self.row_units()
        return self.paragraph_units()

    def paragraph_units(self):
        marker = self.BULLET.match(self.text).group(0)
        first, *rest = Sentences(self.text[len(marker) :]).split()
        indent = " " * len(marker)
        return [marker + first, *(indent + sentence for sentence in rest)]

    def row_units(self):
        cells = self.text.strip("| ").split(" | ")
        first, *rest = Sentences(cells[-1]).split()
        row = "| " + " | ".join([*cells[:-1], first]) + " |"
        return [row, *(f"{ROW_NOTE}{cells[0]}: {sentence}" for sentence in rest)]


class Guide:
    def __init__(self, text):
        self.lines = text.split("\n")

    def units(self):
        fenced = []
        for line in self.lines:
            opens_or_closes = line.lstrip().startswith(FENCE)
            if fenced or opens_or_closes:
                fenced.append(line)
                if opens_or_closes and len(fenced) > 1:
                    yield Unit("\n".join(fenced))
                    fenced = []
            elif line:
                yield from map(Unit, Line(line).units())


class Page:
    TABLE = "|"
    TIGHT_ITEM = re.compile(r"\s*([-*] |\d+\. )")

    def __init__(self, title):
        self.title = title
        self.units = []

    def add(self, text):
        self.units.append(text)

    def words(self):
        return len(self.text().split())

    def long_lines(self):
        return [line for line in self.text().split("\n") if len(line) > LINE_LIMIT]

    def text(self):
        blocks, notes = [f"# {self.title}"], []
        for unit in self.units:
            if unit.startswith(ROW_NOTE):
                notes.append(unit[1:])
                continue
            if notes and not unit.startswith(self.TABLE):
                blocks, notes = [*blocks, *notes], []
            if self.continues(blocks[-1], unit):
                blocks[-1] += "\n" + unit
            else:
                blocks.append(unit)
        return self.relinked("\n\n".join([*blocks, *notes]) + "\n")

    def continues(self, block, unit):
        last_line = block.split("\n")[-1]
        both_rows = last_line.startswith(self.TABLE) and unit.startswith(self.TABLE)
        both_items = self.TIGHT_ITEM.match(last_line) and self.TIGHT_ITEM.match(unit)
        return bool(both_rows or both_items)

    @staticmethod
    def relinked(text):
        return text.replace("](../rfcs/", "](../../rfcs/").replace("](reference/", "](../reference/")


class Splitter:
    HEADING = re.compile(r"#{1,3} (?:[\d.]+ )?")

    def __init__(self, guide, placement):
        self.guide = guide
        self.placement = placement

    def pages(self):
        pages = {file: Page(self.title(file)) for file in self.placement.files()}
        for move, passage in self.passages():
            if move.is_kept():
                for text in self.retitled(move, passage):
                    pages[move.file].add(text)
        return pages

    def passages(self):
        waiting = list(self.placement.moves)
        passages = []
        for unit in self.guide.units():
            if waiting and unit.starts_with(waiting[0].marker):
                passages.append((waiting.pop(0), []))
            passages[-1][1].append(unit)
        if waiting:
            raise SystemExit(f"no text starts with the marker, in its order: {waiting[0].marker}")
        return passages

    def retitled(self, move, passage):
        units = passage
        if move.heading:
            yield f"## {move.heading}"
            units = passage[1:] if passage[0].is_heading() else passage
        for unit in units:
            yield self.HEADING.sub("## ", unit.text, count=1) if unit.is_heading() else unit.text

    @staticmethod
    def title(file):
        return file.removesuffix(".md").replace("-", " ").capitalize()


class SplitCommand:
    def __init__(self, guide_path, placement_path, output):
        self.guide = Guide(Path(guide_path).read_text())
        self.placement = Placement(Path(placement_path).read_text())
        self.output = Path(output)

    def run(self):
        self.output.mkdir(parents=True, exist_ok=True)
        for file, page in Splitter(self.guide, self.placement).pages().items():
            (self.output / file).write_text(page.text())
            over = "OVER THE WORD LIMIT" if page.words() > WORD_LIMIT else ""
            print(f"{page.words():6} {len(page.long_lines()):3} long  {file} {over}")


if __name__ == "__main__":
    SplitCommand(*sys.argv[1:]).run()
