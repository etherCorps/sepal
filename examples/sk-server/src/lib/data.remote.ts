import { command, query } from '$app/server';

let count = 0;

export const getCount = query(() => count);

/** A small argument and a small result: the round trip, and little else. */
export const echo = query('unchecked', (text: string) => text);

export const getItems = query.batch('unchecked', (ids: number[]) => {
	const found = new Map(ids.map((id) => [id, { id, name: `item ${id}` }]));
	return (id: number) => found.get(id);
});

export const addOne = command('unchecked', async (by: number) => {
	count += by;
	await getCount().refresh();
	return count;
});

export const ticks = query.live(async function* () {
	let n = 0;
	while (true) {
		yield n++;
		await new Promise((done) => setTimeout(done, 1000));
	}
});

export const whoAmI = query(async () => {
	const { getRequestEvent } = await import('$app/server');
	return getRequestEvent().locals.user;
});
