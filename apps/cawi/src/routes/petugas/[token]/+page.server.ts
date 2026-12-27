export const load = async ({ locals, params }) => {
	const result = await locals.api.GET('/cawi/v1/staff/{token}', { params: { path: { token: params.token } } });
	return { letter: result.data };
};
