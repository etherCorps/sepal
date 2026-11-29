import * as v from 'valibot';

export const signup = v.object({
	name: v.pipe(v.string(), v.minLength(2)),
	email: v.pipe(v.string(), v.email())
});
