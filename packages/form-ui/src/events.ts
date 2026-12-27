import type { Answers, Value, Change } from './types.ts';

export type AnswerEvent = { id: string; when: string; change: Change };

/** crypto.randomUUID only exists on HTTPS, while tests on a local network often use HTTP. */
export function uuid(): string {
	const b = crypto.getRandomValues(new Uint8Array(16));
	b[6] = ((b[6] ?? 0) & 0x0f) | 0x40;
	b[8] = ((b[8] ?? 0) & 0x3f) | 0x80;
	const hex = Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
	return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

/** Same as `apply` in crates/agora-sync-proto. */
export function applyChange(answers: Answers, change: Change) {
	const put = (values: Value, id: string, answer: Value[string] | null) => {
		if (answer) values[id] = answer;
		else delete values[id];
	};
	if (change.kind === 'jawab') {
		const target = change.roster ? answers.rows[change.roster]?.find((r) => r.key === change.row)?.values : answers.values;
		if (target) put(target, change.variable, change.answer);
	} else if (change.kind === 'tambah_baris') {
		answers.rows[change.roster] ??= [];
		const rows = answers.rows[change.roster];
		if (!rows?.some((r) => r.key === change.row)) rows?.push({ key: change.row, values: {} });
	} else if (change.kind === 'hapus_baris') {
		answers.rows[change.roster] = (answers.rows[change.roster] ?? []).filter((r) => r.key !== change.row);
	} else answers.reasons[change.key] = change.text;
}
