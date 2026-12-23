shader_type spatial;
render_mode unshaded, blend_add, cull_disabled, shadows_disabled, depth_draw_never;

varying float shimmer;

void vertex() {
	vec3 p = MODEL_MATRIX[3].xyz;
	float scale = length(MODEL_MATRIX[0].xyz);
	MODELVIEW_MATRIX = VIEW_MATRIX * mat4(INV_VIEW_MATRIX[0], INV_VIEW_MATRIX[1],
			INV_VIEW_MATRIX[2], MODEL_MATRIX[3]);
	VERTEX.xy *= scale;
	shimmer = smoothstep(0.0, 0.86, p.y) * (0.63 + 0.27 * sin(TIME * 3.1 + p.x * 2.9 + p.z));
}

void fragment() {
	float r = length(UV * 2.0 - 1.0);
	float core = 1.0 - smoothstep(0.075, 0.23, r);
	ALBEDO = COLOR.rgb;
	ALPHA = (core + 0.18 * pow(max(0.0, 1.0 - r), 2.0)) * shimmer * COLOR.a;
}
