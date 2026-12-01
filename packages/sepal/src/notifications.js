// The system's notifications, under `permissions.notifications`: a title,
// a body, and a click on the notification itself. macOS shows them through
// Notification Centre, which asks the user first; Linux through the
// desktop's notification server, or the portal inside Flatpak.

import { host_call, listen } from './host-call.js';

/** @typedef {'granted' | 'denied' | 'default'} Permission the web's names; `default` is not asked yet */
/** @typedef {{ id: string, data: any }} Click the notification that was clicked: its id, and the `data` given to `notify()` */

/**
 * Whether the user lets this app show notifications. On Linux always
 * `granted`: nothing asks there.
 * @returns {Promise<Permission>}
 */
export function permission() {
	return host_call('notifications.permission');
}

/**
 * Ask the user, where the system asks and they have not answered yet;
 * settles with their answer. `notify()` asks too, the first time, and
 * does not settle while the prompt is unanswered: call this to choose the
 * moment.
 * @returns {Promise<Permission>}
 */
export function requestPermission() {
	return host_call('notifications.request');
}

/**
 * Show a notification. `data` is any JSON, up to 4 KB, and comes back with
 * a click: put in it what says which thing the notification is about
 * (`{ issue: 12 }`), since the id is only good for this run of the app.
 * @param {{ title: string, body?: string, data?: unknown }} notification
 * @returns {Promise<string>} its id; rejects when the user has turned the
 *   app's notifications off, or there is nothing to show them. On macOS
 *   the first call asks the user, and waits for the answer
 */
export function notify(notification) {
	return host_call('notifications.notify', notification);
}

/**
 * Hear clicks on this app's notifications. A click nobody had heard yet is
 * kept for the first listener: on macOS a click can start the app, so call
 * this when the app starts and that click is the first one it hears, with
 * the `data` its notification was given by the run before.
 *
 * A click goes to the runtime that showed the notification (the page, or
 * the server code), or to every runtime that listens once that one has gone.
 * @param {(click: Click) => void} listener
 * @returns {() => void} stops listening
 */
export function onClick(listener) {
	return listen('notifications.click', (/** @type {Click | undefined} */ click) => {
		// Dropped clicks (more than the host queues) are just missed.
		if (click) listener(click);
	});
}
