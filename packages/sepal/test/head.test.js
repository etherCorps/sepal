// The <svelte:head> rewrite: what comes out compiles for a custom renderer,
// and sets the title.
import assert from 'node:assert/strict';
import { compile, preprocess } from 'svelte/compiler';
import { head } from '../vite/head.js';

const warnings = [];
const warn = console.warn;
console.warn = (message) => warnings.push(message);

async function rewrite(source) {
	const { code } = await preprocess(source, [head()], { filename: 'Page.svelte' });
	// The real test: Svelte accepts it for a custom renderer.
	compile(code, { filename: 'Page.svelte', experimental: { customRenderer: 'x' } });
	return code;
}

// Untouched without the block.
assert.equal(await rewrite('<p>hi</p>'), '<p>hi</p>');

// A plain title.
assert.equal(await rewrite('<svelte:head><title>About</title></svelte:head>\n<p>hi</p>'), "{(globalThis.document && (globalThis.document.title = `About`), '')}\n<p>hi</p>");

// Expressions, and characters that mean something in a template literal.
const dynamic = await rewrite('<script>let { data } = $props();</script>\n<svelte:head>\n\t<title>{data.name} - `Shop` $5</title>\n</svelte:head>\n<p>hi</p>');
assert.match(dynamic, /document\.title = `\$\{data\.name\} - \\`Shop\\` \\\$5`/);
assert.equal(dynamic.split('\n').length, 5, 'the same number of lines as before');
assert.equal(warnings.length, 0);

// Other head content goes, with a warning that names it.
const meta = await rewrite('<svelte:head><title>T</title><meta name="description" content="x"><link rel="stylesheet" href="/i.css"></svelte:head>');
assert.equal(meta, "{(globalThis.document && (globalThis.document.title = `T`), '')}");
assert.match(warnings[0], /<meta>, <link> in <svelte:head> is ignored.*Page\.svelte/);

// A favicon goes without a warning: `sv create` writes one into the root
// layout, and a project may keep a web build. Any other link still warns.
{
	const before = warnings.length;
	const favicon = await rewrite('<script>import favicon from "./favicon.svg";</script>\n<svelte:head>\n\t<link rel="icon" href={favicon} />\n</svelte:head>\n<p>hi</p>');
	assert.ok(!favicon.includes('<link') && !favicon.includes('svelte:head'), favicon);
	assert.equal(warnings.length, before, warnings.at(-1));
	await rewrite('<svelte:head><link rel="icon" href="/a.svg" /><link rel="stylesheet" href="/a.css" /></svelte:head>');
	await rewrite('<svelte:head><link rel="apple-touch-icon" href="/a.png" /></svelte:head>');
	await rewrite('<svelte:head><link rel={kind} href="/a.png" /></svelte:head>');
	assert.equal(warnings.length, before + 3);
	for (const warning of warnings.slice(before)) assert.match(warning, /^sepal: <link> in <svelte:head> is ignored/);
}

// No title: the block just goes.
assert.equal(await rewrite('<svelte:head><meta charset="utf-8"></svelte:head><p>x</p>'), '<p>x</p>');

// The expression really sets the title when it runs.
const set = new Function('document', 'data', `globalThis.document = document; return ${dynamic.split('\n').find((line) => line.includes('document.title')).slice(1, -1)}`);
const fake = { title: '' };
assert.equal(set(fake, { name: 'Lamp' }), '');
assert.equal(fake.title, 'Lamp - `Shop` $5');

console.warn = warn;
console.log('head: ok');
