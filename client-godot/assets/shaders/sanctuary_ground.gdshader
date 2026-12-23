shader_type spatial;
render_mode specular_disabled;

// R carries street coverage, G cobble relief, B sunlight, A warm/cool variation.
uniform float half_extent = 24.0;
uniform sampler2D field : filter_linear_mipmap, repeat_disable;
uniform sampler2D earth : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
uniform sampler2D turf : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
uniform sampler2D slate : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
varying vec2 ground;

void vertex() {
	ground = VERTEX.xz;
	float away = max(abs(ground.x), abs(ground.y));
	VERTEX.y -= smoothstep(half_extent, half_extent + 1.02, away) * 2.6;
}

vec2 tile(vec2 p) {
	return abs(fract(p * 0.5) * 2.0 - 1.0);
}

void fragment() {
	vec2 uv = ground / (2.0 * half_extent) + 0.5;
	vec4 f = texture(field, uv);
	vec3 grass = texture(turf, tile(ground * 0.18 + 0.27)).rgb;
	vec3 dirt = texture(earth, tile(ground * 0.25 + 0.56)).rgb;
	vec3 chips = texture(slate, tile(ground * 0.35 + f.ba * 0.04)).rgb;
	float patch = smoothstep(0.43, 0.69, chips.r + 0.08 * grass.r);
	float walk = smoothstep(0.34, 0.83, f.r + chips.g - 0.43);
	vec3 garden = mix(grass * vec3(0.94, 1.18, 1.11), dirt, patch * 0.61 + f.r * 0.28);
	vec3 stone = mix(vec3(0.49, 0.46, 0.43), vec3(0.7, 0.57, 0.46), f.a);
	stone *= (0.38 + f.g * 0.82) * (0.55 + chips.r * 0.85);
	stone = mix(stone, dirt * 0.86, smoothstep(0.57, 0.85, chips.r) * 0.66);
	vec3 surface = mix(garden, stone, walk);
	ALBEDO = surface * mix(vec3(0.53, 0.61, 0.72), vec3(0.9, 0.86, 0.84), f.b);
	ROUGHNESS = 0.93;
}
