import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = ({ locals }) => ({ user: locals.user, loadedAt: Date.now() });

export const actions: Actions = {
	default: async ({ request, locals }) => {
		const form = await request.formData();
		return { got: String(form.get('name') ?? ''), user: locals.user };
	}
};
