// sv's official add-ons in a Sepal app: which work, and which cannot yet
// and why. `create-sepal --add` and `sepal add` read it. An add-on is in
// `works` once it has been tried: a project created with it checks, builds
// and renders (`SEPAL_ADDONS=<names> pnpm run test:template`). That run is
// not part of the tests: it is done by hand, and again when the sv pin
// (`SV` in add.js) moves. One that is in neither list has not been tried.
// Runs in Node, and imports nothing: sv.js hands it on to `create-sepal`.

/** Tried with the sv named here; the pin moving means trying them again. */
export const TRIED_WITH = '1.9.0';

/**
 * Tried on 12 Dec 2026, each in a project of its own (and what it is for,
 * used):
 * - tailwindcss: a page with its classes, drawn with them;
 * - mdsvex: a `.svx` route, navigated to and read;
 * - enhanced-img: an `<enhanced:img>`, drawn at its size;
 * - prettier: `format`, and the build after it (it rewraps
 *   `sveltekit(withSepal({ … }))` over lines, which `sepal add` reads);
 * - eslint: `lint` runs and finds nothing in what Sepal writes (it does
 *   find one thing in the test sv's vitest add-on writes);
 * - vitest: the unit tests it writes pass. Its component tests run in a
 *   browser, which was not tried;
 * - ai-tools: it writes files for editors, and the project builds.
 *
 * Not here, though a project with them checks, builds and renders:
 * devtools and experimental. What they are for was not used in an app.
 * @type {string[]}
 */
export const WORKS = ['tailwindcss', 'mdsvex', 'enhanced-img', 'prettier', 'eslint', 'vitest', 'ai-tools'];

/** @type {Record<string, string>} */
export const NOT_YET = {
	playwright: 'it tests pages in a browser, and an app is not one',
	storybook: 'it shows components in a browser, and an app is not one',
	'better-auth': 'it is server code, which an app does not run yet',
	drizzle: 'it is server code, which an app does not run yet',
	paraglide: 'it needs Intl, which the app’s JavaScript engine does not have',
	'sveltekit-adapter': 'a Sepal app’s adapter is sepal/adapter'
};
