import type { RequestHandler } from './$types';

export const GET: RequestHandler = ({ locals, url }) =>
	new Response(`pong ${url.searchParams.get('n') ?? ''} for ${locals.user}`);

export const POST: RequestHandler = async ({ request }) => Response.json({ echoed: await request.json() });
