import { applyChange, uuid, type AnswerEvent } from './events.ts';
import type { Answers, Change } from './types.ts';

const DELAY = 800;
const RETRY = 10_000;
const BATCH = 200;

/**
 * Queue of answer changes. Every event has a unique ID, so resending is safe. Unsent events are kept
 * in this tab only, so that reloading the page does not lose them and answers do not stay behind on
 * a shared computer.
 */
export class EventQueue {
	#events: AnswerEvent[];
	/** Number of leading events being sent, which must not be merged any more. */
	#sending = 0;
	#running: Promise<boolean> | undefined;
	#timer: ReturnType<typeof setTimeout> | undefined;
	#key: string;
	#send: (body: string) => Promise<Response>;
	pending = $state(0);
	offline = $state(false);
	/** Rejected by the server; retrying will not help. */
	rejected = $state('');

	constructor(key: string, send: (body: string) => Promise<Response>) {
		this.#key = `agora:${key}`;
		this.#send = send;
		this.#events = JSON.parse(sessionStorage.getItem(this.#key) ?? '[]');
		this.pending = this.#events.length;
		if (this.pending) this.#later(0);
	}

	/** Applies changes that were not sent yet to the answers from the server. */
	restore(answers: Answers): Answers {
		for (const event of this.#events) applyChange(answers, event.change);
		return answers;
	}

	add(change: Change) {
		const last = this.#events.at(-1);
		const old = last?.change;
		const same =
			this.#events.length > this.#sending &&
			((old?.kind === 'jawab' && change.kind === 'jawab' && old.variable === change.variable && old.row === change.row) ||
				(old?.kind === 'alasan' && change.kind === 'alasan' && old.key === change.key));
		if (same) this.#events.pop();
		// Detached from the Svelte proxy, so older events do not change along.
		this.#events.push({ id: uuid(), when: new Date().toISOString(), change: JSON.parse(JSON.stringify(change)) });
		this.#store();
		this.#later(DELAY);
	}

	#store() {
		this.pending = this.#events.length;
		try {
			if (this.pending) sessionStorage.setItem(this.#key, JSON.stringify(this.#events));
			else sessionStorage.removeItem(this.#key);
		} catch {
			// Storage is full or disabled; the copy in memory is still sent.
		}
	}

	#later(delay: number) {
		clearTimeout(this.#timer);
		if (!this.rejected) this.#timer = setTimeout(() => this.flush(), delay);
	}

	/** Sends everything pending. `true` when the server has received it all. */
	flush(): Promise<boolean> {
		clearTimeout(this.#timer);
		return (this.#running ??= this.#drain().finally(() => (this.#running = undefined)));
	}

	async #drain(): Promise<boolean> {
		while (this.#events.length && !this.rejected) {
			const batch = this.#events.slice(0, BATCH);
			this.#sending = batch.length;
			const response = await this.#send(JSON.stringify({ events: batch })).catch(() => null);
			this.#sending = 0;
			if (!response?.ok) {
				if (response && response.status >= 400 && response.status < 500 && response.status !== 429) {
					const body = await response.json().catch(() => null);
					this.rejected = body?.message ?? 'Jawaban tidak bisa disimpan. Muat ulang halaman.';
				} else {
					this.offline = true;
					this.#later(RETRY);
				}
				return false;
			}
			this.offline = false;
			this.#events.splice(0, batch.length);
			this.#store();
		}
		return !this.#events.length;
	}

	stop() {
		clearTimeout(this.#timer);
	}
}
