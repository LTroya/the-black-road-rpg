shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled, depth_draw_never, blend_mix;

// Soft contact dirt below the solids. These planes are below spell indicators.
void fragment() {
	vec2 p = (UV - 0.5) * 2.0;
	float shade = 1.0 - smoothstep(0.1, 1.0, dot(p, p));
	ALBEDO = vec3(0.062, 0.042, 0.059);
	ALPHA = shade * shade * 0.57;
}
