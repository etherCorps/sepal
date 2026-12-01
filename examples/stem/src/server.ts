// The fixture's server code: a fetch-style handler, one route per thing the
// host's tests check (crates/host/tests/stem.rs).

import { serve } from 'sepal/stem';
import { quit } from 'sepal/app';
import { readTextFile } from 'sepal/fs';
import { minimize } from 'sepal/window';
import { readText } from 'sepal/clipboard';
import { info } from 'sepal/os';
import * as settings from 'sepal/settings';
import { run, spawn, which } from 'sepal/process';
import { getSecret } from 'sepal/secrets';
import { notify, onClick } from 'sepal/notifications';
import { invoke, on } from 'sepal/native';
import { AsyncLocalStorage } from 'node:async_hooks';

const who = new AsyncLocalStorage<string>();
const encoder = new TextEncoder();
const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms));

// The events stream waits for this before its second event.
let release = () => {};
// What `/api/notify` hears of clicks.
let hearing: (() => void) | null = null;
const clicks: unknown[] = [];
let fired = 0;
let cancelled = 0;
// How many chunks of /api/big its source has been asked for.
let pulled = 0;

/** 10 MB in 64 KB chunks, made only as they are asked for. */
function big() {
	pulled = 0;
	return new ReadableStream<Uint8Array>({
		pull(controller) {
			if (pulled === 160) return controller.close();
			pulled++;
			controller.enqueue(new Uint8Array(64 * 1024).fill(97));
		}
	});
}

/** What each call is refused with. */
async function refusals() {
	const refused: Record<string, string> = {};
	const attempt = async (name: string, call: () => Promise<unknown>) => {
		try {
			await call();
			refused[name] = 'allowed';
		} catch (error) {
			refused[name] = String((error as Error).message ?? error);
		}
	};
	await attempt('fs', () => readTextFile('notes.txt', { dir: 'home' }));
	await attempt('window', () => minimize());
	await attempt('clipboard', () => readText());
	await attempt('os', () => info());
	await attempt('settings', () => settings.get('theme'));
	await attempt('process', () => which('sh'));
	await attempt('secrets', () => getSecret('token'));
	await attempt('notifications', () => notify({ title: 'refused' }));
	await attempt('network', () => fetch('https://example.com/'));
	await attempt('node:fs', () => import(/* @vite-ignore */ 'node:' + 'fs'));
	await attempt('page module', () => import(/* @vite-ignore */ 'http://app.localhost/' + 'hello.txt'));
	return refused;
}

function events() {
	return new ReadableStream<Uint8Array>({
		async start(controller) {
			controller.enqueue(encoder.encode('data: 1\n\n'));
			controller.enqueue(encoder.encode(': keep-alive\n\n'));
			await new Promise<void>((done) => (release = done));
			controller.enqueue(encoder.encode(': keep-alive\n\n'));
			controller.enqueue(encoder.encode('data: 2\n\n'));
			controller.close();
		},
		cancel() {
			cancelled++;
		}
	});
}

// Events the stem listens for (`/api/on`, `/api/off`), and what it heard.
const offs = new Map<string, () => void>();
const heard: unknown[] = [];

serve(async (request) => {
	const url = new URL(request.url);
	// Anywhere: the cookies a request gets depend on its path.
	if (url.pathname.endsWith('/echo')) {
		return Response.json({
			method: request.method,
			path: url.pathname + url.search,
			body: await request.text(),
			cookie: request.headers.get('cookie')
		});
	}
	switch (url.pathname) {
		case '/api/hello':
			return new Response('hello from the stem');
		case '/api/context':
			// The value has to survive a host call and a timer, with other requests in between.
			return who.run(url.searchParams.get('who') ?? '', async () => {
				const file = await (await fetch('/hello.txt')).text();
				await sleep(Number(url.searchParams.get('ms') ?? 5));
				return Response.json({ who: who.getStore() ?? null, file: file.trim() });
			});
		case '/api/events':
			return new Response(events(), { headers: { 'content-type': 'text/event-stream' } });
		case '/api/cancelled':
			return Response.json(cancelled);
		case '/api/release':
			release();
			return new Response('released');
		case '/api/cookies/set':
			return new Response('set', {
				headers: [
					['set-cookie', 'theme=dark; Path=/'],
					['set-cookie', 'session=s1; Path=/api; HttpOnly']
				]
			});
		case '/api/storage':
			return Response.json((globalThis as any).__sb.stores.get(url.searchParams.get('key')) ?? null);
		case '/api/notify': {
			// `{ title, data }`: show it from the stem, and remember the
			// clicks the stem hears for `/api/clicks`.
			if (!hearing) hearing = onClick((click) => clicks.push(click));
			return Response.json({ id: await notify(await request.json()) });
		}
		case '/api/clicks':
			return Response.json(clicks);
		case '/api/process': {
			// `{ program, args, keep }`: run it to its end, or with `keep`
			// start it and answer with its pid, leaving it to the stem.
			const { program, args, keep } = await request.json();
			if (!keep) return Response.json(await run(program, args));
			return Response.json({ pid: (await spawn(program, args)).pid });
		}
		case '/api/settings': {
			// `{ action, key, value }`: the stem's side of the settings.
			const { action, key, value } = await request.json();
			if (action === 'set') return Response.json(await settings.set(key, value) ?? null);
			if (action === 'all') return Response.json(await settings.all());
			return Response.json({ value: await settings.get(key) });
		}
		case '/api/navigator':
			return Response.json({ languages: navigator.languages, platform: navigator.platform });
		case '/api/refusals':
			return Response.json(await refusals());
		case '/api/timer':
			setTimeout(() => fired++, Number(url.searchParams.get('ms') ?? 50));
			return new Response('set');
		case '/api/fired':
			return Response.json(fired);
		case '/api/quit':
			setTimeout(() => void quit(), Number(url.searchParams.get('ms') ?? 0));
			return new Response('quitting');
		case '/api/source':
			// From bytecode, a function has no source text to show.
			return new Response(String(refusals));
		case '/api/big':
			return new Response(big());
		case '/api/pulled':
			return Response.json(pulled);
		case '/api/spin':
			// Never returns: what stopping the stem has to get through.
			for (;;);
		case '/api/throws':
			throw new Error('the handler broke');
		case '/api/invoke': {
			// A command from the stem: `{ name, args }` in, its answer or error out.
			const { name, args } = await request.json();
			return invoke(name, args).then(
				(value) => Response.json({ value }),
				(error) => Response.json({ error: String((error as Error).message ?? error) })
			);
		}
		case '/api/on': {
			const { name } = await request.json();
			offs.set(
				name,
				on(name, (value, cut) => heard.push(cut ? { name, dropped: cut.dropped } : { name, value }))
			);
			return Response.json({ listening: name });
		}
		case '/api/off': {
			const { name } = await request.json();
			offs.get(name)?.();
			offs.delete(name);
			return Response.json({ listening: null });
		}
		case '/api/heard':
			return Response.json(heard);
		default:
			return new Response(`nothing at ${url.pathname}`, { status: 404 });
	}
});
