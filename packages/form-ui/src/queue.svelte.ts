import { applyChange, uuid, type Peristiwa } from './events.ts';
import type { Isian, Perubahan } from './types.ts';

const DELAY = 800;
const RETRY = 10_000;
const BATCH = 200;

/**
 * Antrean perubahan isian. Setiap peristiwa ber-ID unik, jadi aman dikirim ulang. Yang belum
 * terkirim disimpan di tab ini saja, supaya muat ulang halaman tidak menghilangkannya dan
 * jawabannya tidak tertinggal di komputer bersama.
 */
export class EventQueue {
	#events: Peristiwa[];
	/** Banyaknya peristiwa di depan yang sedang dikirim, jadi tidak boleh digabung lagi. */
	#sending = 0;
	#running: Promise<boolean> | undefined;
	#timer: ReturnType<typeof setTimeout> | undefined;
	#key: string;
	#send: (body: string) => Promise<Response>;
	pending = $state(0);
	offline = $state(false);
	/** Ditolak server; mengulang tidak akan membantu. */
	rejected = $state('');

	constructor(key: string, send: (body: string) => Promise<Response>) {
		this.#key = `agora:${key}`;
		this.#send = send;
		this.#events = JSON.parse(sessionStorage.getItem(this.#key) ?? '[]');
		this.pending = this.#events.length;
		if (this.pending) this.#later(0);
	}

	/** Memasang perubahan yang belum sempat terkirim ke isian dari server. */
	restore(isian: Isian): Isian {
		for (const event of this.#events) applyChange(isian, event.perubahan);
		return isian;
	}

	add(perubahan: Perubahan) {
		const last = this.#events.at(-1);
		const old = last?.perubahan;
		const same =
			this.#events.length > this.#sending &&
			((old?.jenis === 'jawab' && perubahan.jenis === 'jawab' && old.variabel === perubahan.variabel && old.baris === perubahan.baris) ||
				(old?.jenis === 'alasan' && perubahan.jenis === 'alasan' && old.kunci === perubahan.kunci));
		if (same) this.#events.pop();
		// Lepas dari proxy Svelte, supaya peristiwa lama tidak ikut berubah.
		this.#events.push({ id: uuid(), waktu: new Date().toISOString(), perubahan: JSON.parse(JSON.stringify(perubahan)) });
		this.#store();
		this.#later(DELAY);
	}

	#store() {
		this.pending = this.#events.length;
		try {
			if (this.pending) sessionStorage.setItem(this.#key, JSON.stringify(this.#events));
			else sessionStorage.removeItem(this.#key);
		} catch {
			// Penyimpanan penuh atau dimatikan; salinan di memori tetap dikirim.
		}
	}

	#later(delay: number) {
		clearTimeout(this.#timer);
		if (!this.rejected) this.#timer = setTimeout(() => this.flush(), delay);
	}

	/** Mengirim semua yang tertunda. `true` bila semuanya sudah diterima server. */
	flush(): Promise<boolean> {
		clearTimeout(this.#timer);
		return (this.#running ??= this.#drain().finally(() => (this.#running = undefined)));
	}

	async #drain(): Promise<boolean> {
		while (this.#events.length && !this.rejected) {
			const batch = this.#events.slice(0, BATCH);
			this.#sending = batch.length;
			const response = await this.#send(JSON.stringify({ peristiwa: batch })).catch(() => null);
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
