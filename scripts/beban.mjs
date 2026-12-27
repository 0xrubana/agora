// Uji beban pengisian mandiri: banyak responden mengisi dan mengirim bersamaan.
//
// Perlu API yang memakai basis data kosong khusus uji, dengan satu admin dari `buat-admin`:
//   API=http://127.0.0.1:8099 EMAIL=... SANDI=... node scripts/beban.mjs [responden] [bersamaan]
const base = process.env.API;
if (!base) throw new Error('Isi API, EMAIL, dan SANDI. Jangan arahkan ke basis data yang dipakai.');
const people = Number(process.argv[2] ?? 500);
const parallel = Number(process.argv[3] ?? 100);
const BATCHES = 10;
const EVENTS = 10;

async function call(method, path, token, body, headers = {}) {
	const response = await fetch(base + path, {
		method,
		headers: { 'content-type': 'application/json', ...(token && { authorization: `Bearer ${token}` }), ...headers },
		body: body === undefined ? undefined : JSON.stringify(body)
	});
	const text = await response.text();
	if (!response.ok) throw new Error(`${method} ${path}: ${response.status} ${text}`);
	return text ? JSON.parse(text) : null;
}

const { EMAIL: email, SANDI: password } = process.env;
const next = 'sandi uji beban yang panjang';
let { token } = await call('POST', '/v1/auth/login', '', { email, password });
const me = await call('GET', '/v1/auth/me', token);
if (me.must_change_password) await call('POST', '/v1/auth/password', token, { current: password, new: next });
const roles = ['admin_sistem', 'manajer_kegiatan', 'perancang_kuesioner', 'pengawas', 'metodolog'];
await call('PUT', `/v1/users/${me.id}`, token, { email, name: 'Uji', active: true, roles });

const run = Date.now().toString(36);
const dates = { starts_on: '2026-01-01', ends_on: '2099-12-31' };
const csv = 'kode,nama,tingkat,strata,ukuran\n31,DKI,provinsi,,\n3171,Jaksel,kabupaten,,\n3171010001,Blok A,blok_sensus,kota,40\n';
await call('POST', '/v1/regions/import', token, { csv, valid_from: '2026-01-01' });
const { form } = await call('POST', '/v1/forms', token, { code: `beban_${run}`, title: 'Beban', template: 'kerangka' });
await call('POST', `/v1/forms/${form.id}/versions/1/publish`, token, { revision: 1 });
const campaign = await call('POST', '/v1/campaigns', token, { code: `B${run}`, name: 'Beban', kind: 'survei', copy_from: null, ...dates });
const path = `/v1/campaigns/${campaign.id}`;
const made = await call('POST', `${path}/stages`, token, { kind: 'pendataan', name: 'Pendataan', form_id: form.id, form_version: 1, completion_pct: 100, ...dates });
const stage = made.stages[0].id;
const units = Array.from({ length: people }, (_, i) => `RT-${i};3171010001;Nama ${i};Jalan ${i};;;`);
await call('POST', `${path}/units`, token, { csv: `kode;wilayah;nama;alamat;email;lintang;bujur\n${units.join('\n')}\n` });
await call('PUT', `${path}/status`, token, { status: 'berjalan' });
await call('POST', `/v1/stages/${stage}/invitations`, token, { expires_at: '2099-01-01T00:00:00Z' });
const invitations = await call('GET', `/v1/stages/${stage}/invitations`, token);

const times = { masuk: [], simpan: [], kirim: [] };
async function timed(kind, work) {
	const start = performance.now();
	const result = await work();
	times[kind].push(performance.now() - start);
	return result;
}
const answer = (variabel, isi) => ({
	id: crypto.randomUUID(),
	waktu: new Date().toISOString(),
	perubahan: { jenis: 'jawab', roster: null, baris: null, variabel, jawaban: { isi } }
});

let failures = 0;
async function respondent(invitation, index) {
	const session = await timed('masuk', () => call('POST', '/cawi/v1/enter', '', { token: invitation.token }, { 'x-agora-pengunjung': `uji-${index}` }));
	for (let batch = 0; batch < BATCHES; batch++) {
		const peristiwa = Array.from({ length: EVENTS }, (_, i) =>
			i % 3 === 0 ? answer('v_nama', `Nama ${index}`) : i % 3 === 1 ? answer('v_umur', 20 + batch) : answer('v_bekerja', 1)
		);
		await timed('simpan', () => call('POST', '/cawi/v1/events', session.token, { peristiwa }));
	}
	await timed('kirim', () => call('POST', '/cawi/v1/submit', session.token));
}

const start = performance.now();
let position = 0;
await Promise.all(
	Array.from({ length: parallel }, async (_, worker) => {
		// Disebar 10 ms, karena Windows menolak lebih dari sekitar 200 koneksi baru sekaligus.
		await new Promise((done) => setTimeout(done, worker * 10));
		while (position < invitations.length) {
			const index = position++;
			await respondent(invitations[index], index).catch((e) => {
				if (failures++ < 5) console.error(String(e), e.cause?.code ?? '');
			});
		}
	})
);
const seconds = (performance.now() - start) / 1000;
const events = times.simpan.length * EVENTS;
console.log(`${people} responden, ${parallel} bersamaan, ${seconds.toFixed(1)} detik, ${failures} gagal`);
console.log(`${Math.round(events / seconds)} peristiwa/detik, ${(times.kirim.length / seconds).toFixed(1)} dokumen/detik`);
for (const [kind, list] of Object.entries(times)) {
	list.sort((a, b) => a - b);
	const at = (q) => Math.round(list[Math.floor((list.length - 1) * q)] ?? 0);
	console.log(`${kind}: median ${at(0.5)} ms, p95 ${at(0.95)} ms, p99 ${at(0.99)} ms`);
}
const page = await call('GET', `/v1/stages/${stage}/responses?status=terkirim`, token);
console.log(`tersimpan sebagai terkirim: ${page.total}`);
if (failures || page.total !== people) process.exitCode = 1;
