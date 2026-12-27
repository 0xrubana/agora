// JSON shapes from crates/agora-form. Change together with model.rs, eval.rs, and view.rs.

export type Text = Record<string, string>;
export type Level = 'galat' | 'peringatan' | 'info';
export type Mode = 'wawancara' | 'mandiri';

export type Problem = { level: Level; message: string; line: number; from: number; to: number };
export type ScenarioResult = { name: string; passed: boolean; problems: string[] };

export type Variable = {
	id: string;
	code: string;
	label: Text;
	roster?: string;
	data_type:
		| 'teks'
		| 'bulat'
		| 'desimal'
		| 'tanggal'
		| 'pilihan'
		| 'pilihan_ganda'
		| 'rujukan'
		| 'lokasi'
		| 'foto'
		| 'audio'
		| 'tanda_tangan'
		| 'berkas';
	code_list?: string;
	/** Characters for text, digits for numbers (decimals included). */
	width?: number;
	decimals?: number;
	min?: number;
	max?: number;
	unit?: string;
	special_statuses?: string[];
	confidentiality: 'umum' | 'terbatas' | 'rahasia';
	concept?: Text;
	formula?: string;
};

export type Model = {
	code: string;
	version: number;
	language: string;
	title: Text;
	code_lists: { code: string; options: { code: number; label: Text }[] }[];
	status: { code: string; label: Text }[];
	roster: { id: string; code: string; label: Text; row_label: string; concept?: Text }[];
	variables: Variable[];
	blocks: { id: string; code: string; title: Text; roster?: string; block_mode?: 'daftar_baris' | 'tiap_baris'; fill_order?: 'paralel'; questions: { variable: string }[] }[];
};

export type Report = { problems: Problem[]; scenarios: ScenarioResult[]; publishable: boolean; model: Model | null };

export type Answer = { value: unknown } | { status: string };
export type Value = Record<string, Answer>;
export type Answers = {
	values: Value;
	rows: Record<string, { key: string; values: Value }[]>;
	reasons: Record<string, string>;
};

/** One change to the answers; sent to the server as an event. */
export type Change =
	| { kind: 'jawab'; roster: string | null; row: string | null; variable: string; answer: Answer | null }
	| { kind: 'tambah_baris'; roster: string; row: string }
	| { kind: 'hapus_baris'; roster: string; row: string }
	| { kind: 'alasan'; key: string; text: string };

/** Where photos and files are stored. `save` returns an error message, or null. */
export type MediaStore = { save: (id: string, file: Blob) => Promise<string | null>; url: (id: string) => string };

export type Position = { mode: Mode; block: number; row: string | null };

export type Message = {
	key: string;
	rule: string;
	level: Level;
	when: 'mengisi' | 'kirim';
	text: string;
	anchor: string;
	row: string | null;
	row_label: string | null;
	block: number | null;
	ask_reason: boolean;
};

export type VisibleQuestion = {
	id: string;
	text: string;
	required: boolean;
	options?: { key: string; label: string }[];
};

export type View = {
	blocks: { missing: number; answered: number; errors: number }[];
	active: {
		block: number;
		rows: { key: string; label: string; missing: number; errors: number }[];
		key: string | null;
		questions: VisibleQuestion[];
		/** Every row, only for blocks filled in question by question. */
		grid?: { key: string; questions: VisibleQuestion[] }[];
	} | null;
	messages: Message[];
	computed: { id: string; value: string | null }[];
	answered: number;
	missing: number;
	can_submit: boolean;
};

// The full canonical form, for the questionnaire designer. Formulas are written as text.

export type FullVariable = Omit<Variable, 'confidentiality'> & {
	confidentiality: Variable['confidentiality'] | null;
	to_roster?: string;
	filter?: string;
	exclude_self?: boolean;
};
export type Question = { variable: string; text: { interview: Text; self_completion?: Text }; required: boolean; visible_if?: string };
export type FullBlock = Omit<Model['blocks'][number], 'questions'> & { questions: Question[] };
export type Rule = {
	code: string;
	name?: string;
	roster?: string;
	level: Level;
	when: 'mengisi' | 'kirim' | 'server';
	condition: string;
	anchor: string;
	ask_reason: boolean;
	message: Text;
};
export type ScenarioRow = { roster: string; index: number };
export type ScenarioValue = { number: number } | { text: string } | { multi: number[] } | { status: string } | { row: ScenarioRow };
export type Expectation = { row?: ScenarioRow } & (
	| { rule: { code: string; triggered: boolean } }
	| { question: { variable: string; visible: boolean } }
	| { value: { variable: string; equals: ScenarioValue | null } }
);
export type Scenario = { name: string; fills: { row?: ScenarioRow; values: [string, ScenarioValue][] }[]; expect: Expectation[] };
export type FullModel = Omit<Model, 'variables' | 'blocks'> & { variables: FullVariable[]; blocks: FullBlock[]; rules: Rule[]; scenarios: Scenario[] };
