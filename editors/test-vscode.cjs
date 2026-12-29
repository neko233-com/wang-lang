const assert = require('node:assert/strict');
const { format } = require('./vscode/extension');
const { readFileSync } = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const packageDir = process.argv[4];
const grammar = require(packageDir ? path.resolve(packageDir, 'syntaxes/wang.tmLanguage.json') : './vscode/syntaxes/wang.tmLanguage.json');
const snippets = require(packageDir ? path.resolve(packageDir, 'snippets/wang.json') : './snippets/wang.json');

function expand(prefix) {
    const definition = Object.values(snippets).find(snippet => snippet.prefix === prefix);
    assert.ok(definition, 'Missing snippet: ' + prefix);
    const defaults = new Map([['0', '']]);
    return definition.body.join('\n').replace(/\$\{(\d+):([^{}]*)\}|\$(\d+)/g, (_, key, value, ref) => {
        if (key) defaults.set(key, value);
        const result = defaults.get(key || ref);
        assert.notEqual(result, undefined, 'Unknown snippet reference in ' + prefix);
        return result;
    });
}

async function testEditorEntry(cli, dist) {
    const inspector = expand('wang-inspector').replace(/\}\s*$/, () => expand('wang-button') + '\n}');
    const source = ['// 音量 🐾', inspector, expand('wang-settings'),
        expand('wang-toolbar'), expand('wang-preview'),
        'fn Inspect() { const field = ' + expand('nameof') + '; const owner = ' + expand('typeof') + '; }'
    ].join('\r\n');
    assert.doesNotMatch(source, /fn\s+main\s*\(/);
    assert.match(source, /@Editor\.Button\("Apply", "应用"\)\s+fn Apply\(\)/);
    assert.match(source, /@Editor\.ShowIf\(nameof\(Wave\.enabled\)\)/);
    const normalized = await format(source, cli);
    assert.equal(await format(normalized, cli), normalized);
    const annotation = new RegExp(grammar.repository.annotations.patterns[0].begin, 'u');
    assert.equal(annotation.exec(source)[2], 'Editor.Inspector');
    assert.equal(annotation.exec('@Editor.Button("Run")')[2], 'Editor.Button');
    assert.equal(annotation.exec('@Editor.button("Run")'), null);
    assert.equal(annotation.exec('@editor.Button("Run")'), null);
    if (packageDir) {
        const manifest = require(path.resolve(packageDir, 'package.json'));
        assert.deepEqual(manifest.contributes.snippets, [{ language: 'wang', path: './snippets/wang.json' }]);
        const rule = grammar.repository['anno-values'].patterns.find(p => p.name === 'meta.annotation.query.wang');
        assert.ok(rule, 'Annotation queries should consume the inner parentheses');
        for (const name of ['nameof', 'typeof']) {
            const input = name + '(Wave.enabled), false)';
            assert.equal(input.match(new RegExp(rule.begin))[1], name);
            assert.equal(input.search(new RegExp(rule.end)), input.indexOf(')'));
        }
    }
    if (!dist) return;
    const { createWang } = await import(pathToFileURL(path.join(dist, 'index.mjs')));
    const api = await createWang(readFileSync(path.join(dist, 'wang.wasm')));
    assert.equal(api.definition(source, source.indexOf('Wave.CanEdit') + 5), source.indexOf('fn CanEdit') + 3);
    assert.equal(api.definition(source, source.indexOf('Wave.enabled') + 5), source.indexOf('enabled:'));
    assert.equal(api.definition(source, source.indexOf('typeof(Wave)') + 7), source.indexOf('class Wave') + 6);
    assert.ok(!api.symbols(source).some(s => s.name === 'main'));
    assert.equal(api.format(source), normalized);
}

async function test(cli) {
    const sample = 'fn main() {\r\nconst n = 1;   // 汪\r\n}\r\n';
    const result = await format(sample, cli);
    assert.equal(result, sample.replace('const', '    const'));
    assert.equal(await format(result, cli), result);
    await assert.rejects(format('fn main() { const a = ; }', cli), /refusing to format/);
    await assert.rejects(format(sample, './wang'), /absolute/);

    const primitive = new RegExp('^(?:' + grammar.repository.types.patterns[0].match + ')$');
    const source = readFileSync(path.join(__dirname, '../crates/wang-core/src/types.rs'), 'utf8');
    const names = [...source.matchAll(/"(\w+)" => Type::\w+/g)].map(m => m[1]);
    assert.ok(names.includes('int64'));
    for (const name of names) assert.ok(primitive.test(name), 'Missing Wang type: ' + name);
    for (const short of ['i32', 'i64', 'f64']) assert.ok(!primitive.test(short));
    const declarations = [
        expand('wang-version'), expand('wang-public-const'), expand('wang-public-var'),
        expand('wang-test'), 'fn Count() {', expand('const'), expand('var'), 'count += value;', '}',
    ].join('\n') + '\n';
    const normalized = await format(declarations, cli);
    assert.match(normalized, /public static const Limit/);
    assert.match(normalized, /public static var steps/);
    assert.match(normalized, /@Version\("1"\)/);
    assert.match(normalized, /@Test\s+fn Example/);
    assert.equal(await format(normalized, cli), normalized);
    await testEditorEntry(cli, process.argv[3]);
}

test(process.argv[2]).catch(error => { console.error(error); process.exitCode = 1; });
