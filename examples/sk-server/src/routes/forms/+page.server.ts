import { fail } from '@sveltejs/kit';
import { message, superValidate } from 'sveltekit-superforms';
import { valibot } from 'sveltekit-superforms/adapters';
import { signup } from '#lib/schema.ts';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = async () => ({ form: await superValidate(valibot(signup)) });

export const actions: Actions = {
	default: async ({ request }) => {
		const form = await superValidate(request, valibot(signup));
		if (!form.valid) return fail(400, { form });
		return message(form, `welcome ${form.data.name}`);
	}
};
