import { validCode, type ScenarioRow, type FullBlock, type Answers, type FullModel, type ScenarioValue, type View, type Scenario, type FullVariable } from '@agora/form-ui';

export type Kind = FullVariable['data_type'];

/** A Likert scale is stored as a choice with one of the shared scales below. */
export type TypeChoice = Kind | 'likert';

export const TYPES: { name: string; items: { id: TypeChoice; name: string }[] }[] = [
	{
		name: 'Dasar',
		items: [
			{ id: 'teks', name: 'Teks' },
			{ id: 'bulat', name: 'Bilangan bulat' },
			{ id: 'desimal', name: 'Desimal' },
			{ id: 'tanggal', name: 'Tanggal' }
		]
	},
	{
		name: 'Pilihan (enum)',
		items: [
			{ id: 'pilihan', name: 'Pilih satu' },
			{ id: 'pilihan_ganda', name: 'Pilih beberapa' },
			{ id: 'likert', name: 'Skala Likert' }
		]
	},
	{
		name: 'Lokasi dan berkas',
		items: [
			{ id: 'lokasi', name: 'Titik lokasi' },
			{ id: 'foto', name: 'Foto' },
			{ id: 'audio', name: 'Rekaman suara' },
			{ id: 'tanda_tangan', name: 'Tanda tangan' },
			{ id: 'berkas', name: 'Berkas' }
		]
	}
];

/** Variables with the same scale share one code list. */
export const SCALES: { code: string; name: string; options: string[] }[] = [
	{ code: 'skala_setuju', name: 'Setuju, 5 tingkat', options: ['Sangat tidak setuju', 'Tidak setuju', 'Netral', 'Setuju', 'Sangat setuju'] },
	{ code: 'skala_setuju_4', name: 'Setuju, 4 tingkat (tanpa netral)', options: ['Sangat tidak setuju', 'Tidak setuju', 'Setuju', 'Sangat setuju'] },
	{ code: 'skala_puas', name: 'Puas, 5 tingkat', options: ['Sangat tidak puas', 'Tidak puas', 'Cukup puas', 'Puas', 'Sangat puas'] },
	{ code: 'skala_penting', name: 'Penting, 5 tingkat', options: ['Sangat tidak penting', 'Tidak penting', 'Cukup penting', 'Penting', 'Sangat penting'] },
	{ code: 'skala_sering', name: 'Sering, 5 tingkat', options: ['Tidak pernah', 'Jarang', 'Kadang-kadang', 'Sering', 'Selalu'] }
];

export const isChoice = (type: TypeChoice) => type === 'pilihan' || type === 'pilihan_ganda' || type === 'likert';
export const isNumber = (type: TypeChoice) => type === 'bulat' || type === 'desimal';
export const hasWidth = (type: TypeChoice) => type === 'teks' || isNumber(type);
export const typeOf = (v: FullVariable): TypeChoice => (v.data_type === 'pilihan' && SCALES.some((s) => s.code === v.code_list) ? 'likert' : v.data_type);

export type Limits = Pick<FullVariable, 'width' | 'decimals' | 'min' | 'max'>;
export type LimitTexts = { width: string; min: string; max: string };

export const formatNumber = (n: number) => n.toLocaleString('id-ID', { maximumFractionDigits: 15 });
export const limitTexts = (v: Limits): LimitTexts => ({
	width: v.width === undefined ? '' : v.decimals === undefined ? String(v.width) : `${v.width},${v.decimals}`,
	min: v.min === undefined ? '' : formatNumber(v.min),
	max: v.max === undefined ? '' : formatNumber(v.max)
});

/** Reads the limits as typed. Dots may only separate thousands: 500.000 is five hundred thousand. */
export function readLimits(type: TypeChoice, texts: LimitTexts): { problem: string; limits: Limits } {
	const limits: Limits = {};
	const fail = (problem: string) => ({ problem, limits });
	const width = texts.width.trim();
	if (width && hasWidth(type)) {
		const [, digits, decimals] = /^(\d+)(?:,(\d+))?$/.exec(width) ?? [];
		const largest = type === 'teks' ? 10_000 : 15;
		if (!digits || (decimals === undefined) === (type === 'desimal'))
			return fail(type === 'desimal' ? 'Tulis lebar sebagai jumlah angka dan angka di belakang koma, misalnya 8,2.' : 'Lebar harus berupa bilangan bulat.');
		if (+digits < 1 || +digits > largest) return fail(`Lebar harus 1 sampai ${formatNumber(largest)}.`);
		if (decimals !== undefined && +decimals > +digits) return fail('Angka di belakang koma tidak boleh lebih banyak dari lebarnya.');
		limits.width = +digits;
		if (decimals !== undefined) limits.decimals = +decimals;
	}
	if (!isNumber(type)) return { problem: '', limits };
	for (const field of ['min', 'max'] as const) {
		const text = texts[field].trim();
		if (!text) continue;
		const value = Number(text.replaceAll('.', '').replace(',', '.'));
		if (!/^-?(\d+|\d{1,3}(\.\d{3})+)(,\d+)?$/.test(text) || Math.abs(value) >= 1e15) return fail(`"${text}" bukan angka yang bisa dipakai sebagai batas.`);
		limits[field] = value;
	}
	if (limits.min !== undefined && limits.max !== undefined && limits.min > limits.max) return fail('Minimum lebih besar dari maksimum.');
	return { problem: '', limits };
}

export function applyLimits(v: FullVariable, limits: Limits) {
	for (const key of ['width', 'decimals', 'min', 'max'] as const) {
		if (limits[key] === undefined) delete v[key];
		else v[key] = limits[key];
	}
}

/** Choices typed as "Ya, Tidak". */
export const readOptions = (text: string) => text.split(',').map((o) => o.trim()).filter(Boolean);

/** A code from free text: unique and not a keyword. */
export function newCode(text: string, taken: string[], fallback = 'pertanyaan'): string {
	const words = text
		.toLowerCase()
		.normalize('NFD')
		.replace(/[^a-z0-9\s_]/g, '')
		.trim()
		.split(/[\s_]+/)
		.slice(0, 4)
		.join('_')
		.slice(0, 40);
	const base = validCode(words) ? words : validCode(`${fallback}_${words}`) && words ? `${fallback}_${words}` : fallback;
	let code = base;
	for (let n = 2; taken.includes(code) || !validCode(code); n++) code = `${base}_${n}`;
	return code;
}

export const takenCodes = (m: FullModel) => [...m.variables.map((v) => v.code), ...m.roster.map((r) => r.code)];

/** Variables of one roster must be consecutive, because they are written as one group. */
export function insertVariable(m: FullModel, v: FullVariable) {
	const last = m.variables.findLastIndex((x) => x.roster === v.roster);
	m.variables.splice(last < 0 ? m.variables.length : last + 1, 0, v);
}

export type NewQuestion = { code: string; text: string; type: TypeChoice; required: boolean; limits: Limits; options: string; scale: string };

export function addQuestion(m: FullModel, block: FullBlock, q: NewQuestion) {
	// A renamed variable keeps its ID, so its old name may come back with that ID taken.
	let id = `v_${q.code}`;
	for (let n = 2; m.variables.some((v) => v.id === id); n++) id = `v_${q.code}_${n}`;
	// The label names the data column, so references such as {nama} do not belong in it.
	const label = q.text.replace(/\s*\{[^}]*\}/g, '').trim() || q.code;
	insertVariable(m, { id, code: q.code, label: { [m.language]: label }, data_type: 'teks', confidentiality: 'umum', ...(block.roster && { roster: block.roster }) });
	// Read back: the model may be a reactive copy of what was inserted.
	const added = m.variables.find((v) => v.id === id)!;
	setKind(m, added, q.type, readOptions(q.options));
	if (q.type === 'likert') setScale(m, added, q.scale);
	applyLimits(added, q.limits);
	block.questions.push({ variable: q.code, text: { interview: { [m.language]: q.text } }, required: q.required });
}

const codeOptions = (m: FullModel, labels: string[]) => labels.map((label, i) => ({ code: i + 1, label: { [m.language]: label } }));

export function setKind(m: FullModel, v: FullVariable, type: TypeChoice, options: string[] = []) {
	const kind = type === 'likert' ? 'pilihan' : type;
	const wasLikert = typeOf(v) === 'likert';
	if (kind !== v.data_type) applyLimits(v, {});
	v.data_type = kind;
	delete v.to_roster;
	delete v.filter;
	delete v.exclude_self;
	if (!isNumber(kind)) delete v.unit;
	if (type === 'likert') {
		if (!wasLikert) setScale(m, v, SCALES[0]!.code);
	} else if (!isChoice(kind)) delete v.code_list;
	else if (!v.code_list || wasLikert) {
		const code = newCode(`pilihan ${v.code}`, m.code_lists.map((l) => l.code), 'pilihan');
		m.code_lists.push({ code, options: codeOptions(m, options.length ? options : ['Ya', 'Tidak']) });
		v.code_list = code;
	}
	dropLists(m);
}

export function setScale(m: FullModel, v: FullVariable, code: string) {
	const scale = SCALES.find((s) => s.code === code);
	if (!scale) return;
	if (!m.code_lists.some((l) => l.code === code)) m.code_lists.push({ code, options: codeOptions(m, scale.options) });
	v.code_list = code;
	dropLists(m);
}

function dropLists(m: FullModel) {
	m.code_lists = m.code_lists.filter((l) => m.variables.some((v) => v.code_list === l.code));
}

/** Odd parts are inside quotes, so they are not variable names. */
const mentions = (formula: string | undefined, code: string) =>
	!!formula?.split('"').some((part, i) => i % 2 === 0 && new RegExp(`\\b${code}\\b`).test(part));

/** Rules and visibility conditions that use a variable. */
export function dependents(m: FullModel, code: string) {
	return {
		rules: m.rules.filter((r) => r.anchor === code || mentions(r.condition, code)),
		questions: m.blocks.flatMap((b) => b.questions).filter((q) => q.variable !== code && mentions(q.visible_if, code))
	};
}

/** Rules that use this question are removed too, and visibility conditions that use it are cleared. */
export function removeQuestion(m: FullModel, block: FullBlock, index: number) {
	const [q] = block.questions.splice(index, 1);
	if (!q || m.blocks.some((b) => b.questions.some((x) => x.variable === q.variable))) return;
	const { rules, questions } = dependents(m, q.variable);
	m.rules = m.rules.filter((r) => !rules.includes(r));
	for (const other of questions) delete other.visible_if;
	m.variables = m.variables.filter((v) => v.code !== q.variable);
	dropLists(m);
}

export function removeBlock(m: FullModel, index: number) {
	const block = m.blocks[index];
	if (!block) return;
	while (block.questions.length) removeQuestion(m, block, 0);
	m.blocks.splice(index, 1);
	m.roster = m.roster.filter((r) => m.variables.some((v) => v.roster === r.code));
}

/** A plain block, a new list with its own rows, or questions for every row of an existing list. */
export function addBlock(m: FullModel, title: string, kind: 'sekali' | 'daftar' | 'tiap', roster: string, parallel = false) {
	const text = (t: string) => ({ [m.language]: t });
	const code = newCode(title, m.blocks.map((b) => b.code), 'bagian');
	const block: FullBlock = { id: `b_${code}`, code, title: text(title), questions: [] };
	if (kind === 'daftar') {
		const list = newCode(roster, takenCodes(m), 'daftar');
		const name = newCode('nama', [...takenCodes(m), list], 'nama');
		m.roster.push({ id: `r_${list}`, code: list, label: text(roster), row_label: name });
		insertVariable(m, { id: `v_${name}`, code: name, label: text('Nama'), data_type: 'teks', confidentiality: 'rahasia', roster: list });
		block.roster = list;
		block.block_mode = 'daftar_baris';
		block.questions.push({ variable: name, text: { interview: text('Siapa nama {urutan}?'.replace('{urutan}', `${roster.toLowerCase()} ke-{urutan}`)) }, required: true });
	} else if (kind === 'tiap') {
		block.roster = roster;
		block.block_mode = 'tiap_baris';
	}
	if (parallel && block.roster) block.fill_order = 'paralel';
	m.blocks.push(block);
}

/** Renames a variable everywhere. Its ID stays the same, so existing data stays connected. */
export function renameVariable(m: FullModel, from: string, to: string) {
	const word = new RegExp(`\\b${from}\\b`, 'g');
	// Odd parts are inside quotes, so they are not variable names.
	const formula = (text: string) =>
		text
			.split('"')
			.map((part, i) => (i % 2 ? part : part.replace(word, to)))
			.join('"');
	const inText = (text: Record<string, string>) => {
		for (const key in text) text[key] = (text[key] ?? '').replace(new RegExp(`\\{([^}]*)\\}`, 'g'), (all) => all.replace(word, to));
	};
	const same = (code: string) => (code === from ? to : code);
	for (const v of m.variables) {
		v.code = same(v.code);
		if (v.formula) v.formula = formula(v.formula);
		if (v.filter) v.filter = formula(v.filter);
	}
	for (const r of m.roster) r.row_label = same(r.row_label);
	for (const q of m.blocks.flatMap((b) => b.questions)) {
		q.variable = same(q.variable);
		if (q.visible_if) q.visible_if = formula(q.visible_if);
		inText(q.text.interview);
		if (q.text.self_completion) inText(q.text.self_completion);
	}
	for (const r of m.rules) {
		r.anchor = same(r.anchor);
		r.condition = formula(r.condition);
		inText(r.message);
	}
	for (const u of m.scenarios) {
		for (const fills of u.fills) for (const pair of fills.values) pair[0] = same(pair[0]);
		for (const h of u.expect) {
			if ('question' in h) h.question.variable = same(h.question.variable);
			if ('value' in h) h.value.variable = same(h.value.variable);
		}
	}
}

/** Rules whose message appears in this block. Rules without a block are shown in the last one. */
export function blockRules(m: FullModel, index: number) {
	const blockOf = (code: string) => m.blocks.findIndex((b) => b.questions.some((q) => q.variable === code));
	return m.rules.filter((r) => {
		const found = blockOf(r.anchor);
		return (found < 0 ? m.blocks.length - 1 : found) === index;
	});
}

/** Initial condition of a new rule, depending on the data type. */
export function defaultCondition(m: FullModel, v: FullVariable): string {
	if (isNumber(v.data_type)) return `${v.code} < 0`;
	const first = m.code_lists.find((l) => l.code === v.code_list)?.options[0]?.code;
	if (v.data_type === 'pilihan' && first !== undefined) return `${v.code} = ${first}`;
	return `bukan terisi(${v.code})`;
}

/** Drops scenario references to questions, lists, or rules that no longer exist. */
export function tidyScenarios(m: FullModel) {
	const variable = (code: string) => m.variables.some((v) => v.code === code);
	const exists = (at?: ScenarioRow) => !at || m.roster.some((r) => r.code === at.roster);
	for (const u of m.scenarios) {
		u.fills = u.fills.filter((fills) => exists(fills.row));
		for (const fills of u.fills) fills.values = fills.values.filter(([code]) => variable(code));
		u.fills = u.fills.filter((fills) => fills.row || fills.values.length);
		u.expect = u.expect.filter((h) => {
			if (!exists(h.row)) return false;
			if ('rule' in h) return m.rules.some((r) => r.code === h.rule.code);
			return variable('value' in h ? h.value.variable : h.question.variable);
		});
	}
	m.scenarios = m.scenarios.filter((u) => u.expect.length);
}

/** A test scenario from the preview: its answers, and which rules were triggered. */
export function scenario(m: FullModel, name: string, answers: Answers, view: View): Scenario {
	const byId = new Map(m.variables.map((v) => [v.id, v]));
	const position = (key: string): ScenarioRow | undefined => {
		for (const r of m.roster) {
			const index = answers.rows[r.id]?.findIndex((x) => x.key === key) ?? -1;
			if (index >= 0) return { roster: r.code, index };
		}
	};
	const valuesOf = (values: Answers['values']) =>
		Object.entries(values).flatMap(([id, answer]): [string, ScenarioValue][] => {
			const v = byId.get(id);
			if (!v) return [];
			if ('status' in answer) return [[v.code, { status: answer.status }]];
			const value = answer.value;
			if (typeof value === 'number') return [[v.code, { number: value }]];
			if (Array.isArray(value)) return [[v.code, { multi: value }]];
			if (typeof value !== 'string') return [];
			if (v.data_type !== 'rujukan') return [[v.code, { text: value }]];
			const row = position(value);
			return row ? [[v.code, { row }]] : [];
		});
	const fired = view.messages.map((p) => ({ code: p.rule, row: p.row ? position(p.row) : undefined }));
	const quiet = m.rules.filter((r) => r.when !== 'server' && !fired.some((f) => f.code === r.code));
	return {
		name,
		fills: [
			...(Object.keys(answers.values).length ? [{ values: valuesOf(answers.values) }] : []),
			...m.roster.flatMap((r) => (answers.rows[r.id] ?? []).map((row, index) => ({ row: { roster: r.code, index }, values: valuesOf(row.values) })))
		],
		expect: [
			...fired.map((f) => ({ rule: { code: f.code, triggered: true }, ...(f.row && { row: f.row }) })),
			...quiet.map((r) => ({ rule: { code: r.code, triggered: false } }))
		]
	};
}
