import type { Handle } from '@sveltejs/kit';

export const handle: Handle = async ({ event, resolve }) => {
	event.locals.user = 'spike-user';
	const response = await resolve(event);
	response.headers.set('x-hooked', 'yes');
	return response;
};
