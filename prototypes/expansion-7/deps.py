import os, re, sys
root = 'src'
files = {}
for dirpath, _, names in os.walk(root):
    for name in names:
        if name.endswith('.rs'):
            path = os.path.join(dirpath, name)[len(root) + 1:]
            files[path] = open(os.path.join(root, path)).read()

def module_file(parts):
    for candidate in ('/'.join(parts) + '.rs', '/'.join(parts) + '/mod.rs'):
        if candidate in files:
            return candidate

def folder(path):
    stem = path[:-3]
    return stem if stem in {p[:-3] for p in files} and any(f.startswith(stem + '/') for f in files) else os.path.dirname(path) or '.'

edges = {f: set() for f in files}
for path, text in files.items():
    here = path[:-3].split('/')
    if here[-1] in ('lib', 'mod'):
        here = here[:-1]
    for use in re.findall(r'use (crate|super)::([^;]+);', text):
        base = [] if use[0] == 'crate' else here[:-1]
        head = re.split(r'::\{|::[A-Z{]', use[1])[0]
        parts = base + [p for p in head.split('::') if p and p[0].islower()]
        while parts and not module_file(parts):
            parts = parts[:-1]
        target = module_file(parts) if parts else None
        if target and target != path:
            edges[path].add(target)

def cycles(graph):
    found = []
    for start in graph:
        stack, seen = [start], set()
        while stack:
            node = stack.pop()
            for target in graph[node]:
                if target == start:
                    found.append(start)
                elif target not in seen:
                    seen.add(target)
                    stack.append(target)
    return sorted(set(found))


print('file cycles:', cycles(edges))

def owner_node(path, level):
    stem = path[:-3]
    parts = stem.split('/')
    depth = 0 if level == '' else len(level.split('/'))
    if level and not (stem == level or stem.startswith(level + '/')):
        return None
    if stem == level:
        return '(module file)'
    return parts[depth]

levels = {''} | {f[:-3] for f in files if any(g.startswith(f[:-3] + '/') for g in files)}
bad = {}
for level in sorted(levels):
    graph = {}
    for path, targets in edges.items():
        a = owner_node(path, level)
        if a is None:
            continue
        graph.setdefault(a, set())
        for target in targets:
            b = owner_node(target, level)
            if b is not None and b != a:
                graph[a].add(b)
                graph.setdefault(b, set())
    found = cycles(graph)
    if found:
        bad[level or '(crate)'] = found
print('sibling cycles by level:', bad)
