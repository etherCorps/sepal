import type { RequestHandler } from './$types';

// Loaded on the first request, so that a library that cannot load here
// breaks this endpoint and not the server.
const handle: RequestHandler = async ({ request }) => {
	try {
		const { auth } = await import('#lib/auth.ts');
		return await auth.handler(request);
	} catch (error) {
		const e = error as Error;
		return new Response(`better-auth failed: ${e?.message ?? e}\n${e?.stack ?? ''}`, { status: 599 });
	}
};

export const GET = handle;
export const POST = handle;
