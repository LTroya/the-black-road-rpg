shader_type spatial;
render_mode unshaded, blend_add, cull_disabled, depth_draw_never, shadows_disabled, fog_disabled;

// Seconds after contact, or 0..1 during a cast. No wall clock or random texture.
// Keep in step with the gallery shader in heroEffects.ts.
uniform float age = 0.0;
uniform float intensity = 1.0;

void vertex() {
	float open = clamp((age - CUSTOM0.w) / max(0.001, UV.x - CUSTOM0.w), 0.0, 1.0);
	float close = clamp((age - UV.y) / max(0.001, CUSTOM1.w - UV.y), 0.0, 1.0);
	VERTEX = mix(CUSTOM0.xyz, VERTEX, open * (2.0 - open));
	VERTEX = mix(VERTEX, CUSTOM1.xyz, close * (2.0 - close));
	COLOR.a *= smoothstep(0.0, 1.0, open) * (1.0 - smoothstep(0.0, 1.0, close));
}

void fragment() {
	ALBEDO = COLOR.rgb;
	ALPHA = COLOR.a * intensity;
}
