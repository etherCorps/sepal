// Running other programs, under `permissions.process`: `true`, or a list of
// program names and absolute paths. Never through a shell: a program and
// its arguments, as they are. The host collects a child's output and
// signals once (`process.output`); this takes what there is
// (`process.read`). Nothing here runs on a timer.

import { host_call, listen } from './host-call.js';

/** @typedef {{ code: number | null, signal: string | null }} Exit how it ended: its exit code, or the signal that ended it */
/** @typedef {{ stdout: string, stderr: string }} Output */
/**
 * @typedef {object} Options
 * @property {string} [cwd] the folder it runs in. A bundled app's own is `/`: give one.
 * @property {Record<string, string>} [env] variables added to the app's own
 * @property {(output: Output) => void} [onOutput]
 *   hears what it writes from the first byte on; `child.onOutput` adds more
 */
/** @typedef {'SIGTERM' | 'SIGKILL' | 'SIGINT' | 'SIGHUP' | 'SIGQUIT'} Signal */
/**
 * @typedef {object} Child
 * @property {number} pid
 * @property {(listener: (output: Output) => void) => () => void} onOutput
 *   hear what it writes, as text, as it comes; returns what stops it. To
 *   miss nothing, give `onOutput` to `spawn()`: what is taken while nobody
 *   listens is dropped.
 * @property {(data: string) => Promise<void>} write to its input
 * @property {() => Promise<void>} close end its input
 * @property {(signal?: Signal) => Promise<void>} kill
 *   signal it and everything it started (its process group); SIGTERM unless said
 * @property {Promise<Exit>} exit settles once, after its last output
 */

/** What takes each running child's output, by id. @type {Map<number, () => void>} */
const children = new Map();
/** @type {(() => void) | null} */
let off = null;

/** `run()` keeps at most this much output, in characters. */
const RUN_LIMIT = 1 << 20;

/**
 * Start a program. `program` is a name or an absolute path, and has to be
 * in `permissions.process` as written (unless that is `true`). A name is
 * looked for in the app's `PATH` and then in the usual install folders
 * (`/usr/local/bin`, Homebrew's, `~/.local/bin`, `~/.cargo/bin`, the
 * version managers' shim folders, …), because a bundled app opened from
 * Finder does not get the shell profile's `PATH`. nvm's folders are not
 * among them: list the absolute path.
 *
 * The child belongs to this runtime: when it goes (a reload, the window
 * closing, the app quitting), the child and what it started are killed.
 * A child that writes more than 256 KB nobody takes waits, as it would on
 * a terminal nobody reads.
 *
 * Output is text (UTF-8). A program that writes binary data to its output
 * comes out damaged: have it write to a file, and read that.
 *
 * @param {string} program
 * @param {string[]} [args]
 * @param {Options} [options]
 * @returns {Promise<Child>} rejects when it is not allowed, not found or cannot start
 */
export async function spawn(program, args = [], options = {}) {
	off ??= listen('process.output', (/** @type {{ id: number } | undefined} */ signal, /** @type {unknown} */ cut) => {
		// The host dropped signals: whose they were is lost, so every
		// child takes what it has.
		if (cut) for (const take of [...children.values()]) take();
		else if (signal) children.get(signal.id)?.();
	});
	const { id, pid } = await host_call('process.spawn', { program, args, cwd: options.cwd, env: options.env });
	/** @type {Set<(output: Output) => void>} */
	const listeners = new Set();
	if (options.onOutput) listeners.add(options.onOutput);
	/** @type {(exit: Exit) => void} */
	let ended = () => {};
	const exit = /** @type {Promise<Exit>} */ (new Promise((resolve) => (ended = resolve)));
	// One read at a time, in order; a signal during one means another.
	let reading = false;
	let again = false;
	const take = () => {
		if (reading) {
			again = true;
			return;
		}
		reading = true;
		host_call('process.read', { id }).then(
			(/** @type {Output & { exit?: Exit }} */ taken) => {
				reading = false;
				if (taken.stdout || taken.stderr) {
					for (const listener of [...listeners]) listener({ stdout: taken.stdout, stderr: taken.stderr });
				}
				if (taken.exit) {
					children.delete(id);
					ended(taken.exit);
				} else if (again) {
					again = false;
					take();
				}
			},
			(/** @type {Error} */ error) => {
				// The host no longer has it (it cannot say how it ended).
				reading = false;
				children.delete(id);
				/** @type {any} */ (globalThis).console.error(error.message);
				ended({ code: null, signal: null });
			}
		);
	};
	children.set(id, take);
	// A signal that came before `process.spawn` answered found no child
	// here, and counts as sent until something reads. Read now.
	take();
	return {
		pid,
		onOutput(listener) {
			listeners.add(listener);
			return () => void listeners.delete(listener);
		},
		write: (data) => host_call('process.write', { id, data }),
		close: () => host_call('process.close', { id }),
		kill: (signal = 'SIGTERM') => host_call('process.kill', { id, signal }),
		exit
	};
}

/**
 * Run a program to its end and collect what it wrote, up to 1 MB. Its
 * input is closed. A program that fails still resolves: look at `code`.
 * @param {string} program
 * @param {string[]} [args]
 * @param {Options} [options]
 * @returns {Promise<Exit & Output>} rejects past 1 MB of output (the program is killed)
 */
export async function run(program, args = [], options = {}) {
	let stdout = '';
	let stderr = '';
	let over = false;
	const child = await spawn(program, args, {
		...options,
		onOutput(output) {
			if (over) return;
			stdout += output.stdout;
			stderr += output.stderr;
			if (stdout.length + stderr.length > RUN_LIMIT) {
				over = true;
				child.kill('SIGKILL').catch(() => {});
			}
		}
	});
	child.close().catch(() => {});
	const exit = await child.exit;
	if (over) throw new Error(`${program} wrote more than 1 MB: use spawn() and take its output as it comes`);
	return { ...exit, stdout, stderr };
}

/**
 * The file that would run for a program in `permissions.process`, or null
 * when there is none: to say so before the user needs it.
 * @param {string} program a listed name or absolute path
 * @returns {Promise<string | null>}
 */
export function which(program) {
	return host_call('process.which', { program });
}
